<?php

namespace Tests\Feature\Applications;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\JobListing;
use App\Models\Resume;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 5.0: Unified application workflow.
 */
class ApplicationWorkflowTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeJob(array $overrides = []): JobListing
    {
        return JobListing::create(array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build reliable PHP APIs.',
            'location' => 'Berlin',
            'country' => 'DE',
        ], $overrides));
    }

    public function test_workflow_summary_for_job_without_application(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Dev', 'required_skills' => ['PHP'], 'country' => 'DE', 'remote_type' => 'remote', 'sponsorship_status' => 'supported']);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}/workflow", self::SPA_HEADERS)->assertStatus(200);
        $w = $resp->json('workflow');
        $this->assertSame($job->id, $w['job_id']);
        $this->assertNull($w['application_id']);
        $this->assertSame('not_tracked', $w['application_status']);
        $this->assertNotEmpty($w['steps']);
        $this->assertGreaterThan(0, $w['total_count']);
        $this->assertTrue($w['manual_approval_required']);
        $this->assertNotEmpty($w['disclaimer']);
        // job_discovered and match_assessed should be complete
        $discovered = collect($w['steps'])->firstWhere('key', 'job_discovered');
        $this->assertTrue($discovered['completed']);
        $match = collect($w['steps'])->firstWhere('key', 'match_assessed');
        $this->assertTrue($match['completed']);
    }

    public function test_workflow_progress_and_resume_with_application(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['phone' => '1', 'location' => 'Berlin', 'country' => 'DE', 'summary' => 'x', 'skills' => ['PHP']]);
        Resume::create(['user_id' => $user->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Dev', 'required_skills' => ['PHP'], 'country' => 'DE', 'remote_type' => 'remote', 'sponsorship_status' => 'supported']);
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft', 'cover_letter' => 'Hi'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        // Add preparation record
        ApplicationPreparation::create([
            'user_id' => $user->id,
            'application_id' => $appId,
            'job_listing_id' => $job->id,
            'type' => 'full',
            'content' => ['cover_letter' => 'Draft CL'],
        ]);
        // Interview prep is stored in its own table
        \App\Models\InterviewPreparation::create([
            'user_id' => $user->id,
            'application_id' => $appId,
            'content' => ['questions' => ['q1']],
        ]);

        $resp = $this->getJson("/api/v1/applications/{$appId}/workflow", self::SPA_HEADERS)->assertStatus(200);
        $w = $resp->json('workflow');
        $this->assertSame($appId, $w['application_id']);
        $this->assertSame('draft', $w['application_status']);
        $tracked = collect($w['steps'])->firstWhere('key', 'application_created');
        $this->assertTrue($tracked['completed']);
        $prep = collect($w['steps'])->firstWhere('key', 'preparation_done');
        $this->assertTrue($prep['completed']);
        $cl = collect($w['steps'])->firstWhere('key', 'cover_letter_ready');
        $this->assertTrue($cl['completed']);
        $this->assertTrue($w['prepared_documents']['cover_letter']);
        $this->assertTrue($w['prepared_documents']['interview_prep']);
        $this->assertFalse($w['prepared_documents']['follow_up']);
        $this->assertGreaterThan(0, $w['completed_count']);
    }

    public function test_workflow_application_status_synchronization(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Dev', 'country' => 'DE']);
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        // Mark as applied
        $this->patchJson("/api/v1/applications/{$appId}/status", ['status' => 'applied'], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->getJson("/api/v1/applications/{$appId}/workflow", self::SPA_HEADERS)->assertStatus(200);
        $w = $resp->json('workflow');
        $this->assertSame('applied', $w['application_status']);
        $applied = collect($w['steps'])->firstWhere('key', 'applied_externally');
        $this->assertTrue($applied['completed']);
    }

    public function test_workflow_ownership_enforcement(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $job = $this->makeJob(['title' => 'PHP Dev', 'country' => 'DE']);
        $app = $owner->applications()->create(['job_listing_id' => $job->id, 'status' => 'draft']);

        $this->actingAs($other);
        $this->getJson("/api/v1/applications/{$app->id}/workflow", self::SPA_HEADERS)->assertStatus(403);
        $this->getJson("/api/v1/jobs/{$job->id}/workflow?application_id={$app->id}", self::SPA_HEADERS)->assertStatus(200); // job workflow accessible, but application won't be loaded for other user
    }

    public function test_workflow_job_with_application_id(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Dev', 'country' => 'DE']);
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        $resp = $this->getJson("/api/v1/jobs/{$job->id}/workflow?application_id={$appId}", self::SPA_HEADERS)->assertStatus(200);
        $w = $resp->json('workflow');
        $this->assertSame($appId, $w['application_id']);
        $this->assertSame('draft', $w['application_status']);
    }

    public function test_regressions_matching_eligibility_readiness_applications_saved_searches_notifications(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Engineer', 'requirements' => 'PHP, Laravel.', 'required_skills' => ['PHP'], 'country' => 'US']);

        // Workflow endpoint
        $this->getJson("/api/v1/jobs/{$job->id}/workflow", self::SPA_HEADERS)->assertStatus(200)->assertJsonStructure(['workflow' => ['current_stage', 'steps', 'pending_actions']]);

        // Matching/recommended
        $rec = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $row = collect($rec->json('data'))->firstWhere('job.id', $job->id);
        $this->assertNotNull($row);
        $this->assertArrayHasKey('eligibility_assessment', $row['match']);

        // Readiness
        $this->getJson("/api/v1/jobs/{$job->id}/readiness", self::SPA_HEADERS)->assertStatus(200)->assertJsonStructure(['readiness' => ['readiness_status', 'checklist']]);

        // Applications
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');
        $this->getJson("/api/v1/applications/{$appId}", self::SPA_HEADERS)->assertStatus(200);

        // Saved searches
        $this->postJson('/api/v1/saved-searches', ['name' => 'WF Reg', 'criteria' => ['q' => 'PHP'], 'alerts_enabled' => false], self::SPA_HEADERS)->assertStatus(201);

        // Notifications
        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->assertStatus(200);
    }
}
