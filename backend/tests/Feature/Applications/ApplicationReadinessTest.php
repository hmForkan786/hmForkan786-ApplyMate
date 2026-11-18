<?php

namespace Tests\Feature\Applications;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\Education;
use App\Models\Experience;
use App\Models\JobListing;
use App\Models\Profile;
use App\Models\Resume;
use App\Models\ResumeAnalysis;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.9: Application readiness & pre-apply checklist.
 *
 * - Deterministic readiness status + checklist from available evidence.
 * - Progress persistence and ownership.
 * - Incomplete/unknown evidence handled without fabrication.
 */
class ApplicationReadinessTest extends TestCase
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

    /**
     * @param array<int,array<string,mixed>> $checklist
     * @return array<string,mixed>|null
     */
    private function findItem(array $checklist, string $id): ?array
    {
        foreach ($checklist as $item) {
            if (($item['id'] ?? null) === $id) {
                return $item;
            }
        }
        return null;
    }

    public function test_ready_status_when_profile_resume_skills_and_cover_letter_complete(): void
    {
        $user = User::factory()->create();
        $user->profile()->create([
            'phone' => '123',
            'location' => 'Berlin',
            'country' => 'DE',
            'summary' => 'Backend dev',
            'skills' => ['PHP', 'Laravel'],
        ]);
        Education::create(['user_id' => $user->id, 'institution' => 'Uni', 'degree' => 'BSc', 'field_of_study' => 'CS', 'start_date' => '2018-01-01', 'end_date' => '2021-01-01']);
        Experience::create(['user_id' => $user->id, 'company' => 'Co', 'title' => 'Dev', 'start_date' => '2020-01-01', 'end_date' => '2024-01-01', 'is_current' => false]);
        $resumeForAnalysis = Resume::create(['user_id' => $user->id, 'original_name' => 'ra.pdf', 'stored_path' => 'resumes/ra.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        ResumeAnalysis::create(['user_id' => $user->id, 'resume_id' => $resumeForAnalysis->id, 'status' => 'completed', 'extracted' => ['skills' => ['PHP', 'Laravel']]]);
        $resume = Resume::create(['user_id' => $user->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'PHP Engineer',
            'description' => 'PHP Laravel role.',
            'required_skills' => ['PHP'],
            'country' => 'DE',
            'remote_type' => 'remote',
            'sponsorship_status' => 'supported',
        ]);

        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft', 'cover_letter' => 'Hello', 'resume_id' => $resume->id], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        $resp = $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $r = $resp->json('readiness');
        $this->assertSame('ready', $r['readiness_status']);
        $this->assertGreaterThan(0, $r['completed_count']);
        $this->assertNotEmpty($r['checklist']);
        $this->assertArrayHasKey('disclaimer', $r);
        $this->assertStringContainsString('does not guarantee', $r['disclaimer']);

        $profileItem = $this->findItem($r['checklist'], 'profile_completeness');
        $this->assertSame('met', $profileItem['status']);
        $resumeItem = $this->findItem($r['checklist'], 'resume_available');
        $this->assertSame('met', $resumeItem['status']);
        $coverItem = $this->findItem($r['checklist'], 'cover_letter');
        $this->assertSame('met', $coverItem['status']);
        $reqItem = $this->findItem($r['checklist'], 'required_skills');
        $this->assertSame('met', $reqItem['status']);
    }

    public function test_needs_preparation_when_missing_required_skills_no_resume_and_incomplete_profile(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'Go Engineer',
            'description' => 'Go role.',
            'required_skills' => ['Go', 'Kubernetes'],
            'country' => 'DE',
        ]);

        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        $resp = $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $r = $resp->json('readiness');
        $this->assertSame('needs_preparation', $r['readiness_status']);

        $profileItem = $this->findItem($r['checklist'], 'profile_completeness');
        $this->assertSame('missing', $profileItem['status']);
        $resumeItem = $this->findItem($r['checklist'], 'resume_available');
        $this->assertSame('missing', $resumeItem['status']);
        $reqItem = $this->findItem($r['checklist'], 'required_skills');
        $this->assertSame('missing', $reqItem['status']);
        $this->assertStringContainsString('Go', implode(' ', $reqItem['evidence'] ?? []));
    }

    public function test_ready_with_warnings_when_unknown_requirements_but_core_complete(): void
    {
        $user = User::factory()->create();
        $user->profile()->create([
            'phone' => '123',
            'location' => 'Berlin',
            'country' => 'DE',
            'summary' => 'Dev',
            'skills' => ['PHP'],
        ]);
        Resume::create(['user_id' => $user->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($user);

        // Job with unknown sponsorship and no explicit language requirement but unknown work auth (cross-border-ish)
        $job = $this->makeJob([
            'title' => 'PHP Dev',
            'description' => 'PHP role with possible degree requirement.',
            'required_skills' => ['PHP'],
            'country' => 'US', // cross-border from DE
            'remote_type' => 'on_site',
            'sponsorship_status' => 'unknown',
        ]);

        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft', 'cover_letter' => 'Hi'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        $resp = $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $r = $resp->json('readiness');
        $this->assertSame('ready_with_warnings', $r['readiness_status']);
        $verifyItem = $this->findItem($r['checklist'], 'verify_unknown_requirements');
        $this->assertNotNull($verifyItem);
        $this->assertSame('unknown', $verifyItem['status']);
    }

    public function test_unknown_insufficient_evidence_when_no_profile_or_resume_and_no_data(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'Generic',
            'description' => 'Do work.',
        ]);

        // Job-level readiness (no application) should be unknown/insufficient
        $resp = $this->getJson("/api/v1/jobs/{$job->id}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $r = $resp->json('readiness');
        $this->assertSame('unknown_insufficient_evidence', $r['readiness_status']);
        $this->assertNotEmpty($r['checklist']);
    }

    public function test_document_requirements_extracted_from_job_description_deterministically(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['phone' => '1', 'location' => 'Berlin', 'country' => 'DE', 'summary' => 'x', 'skills' => ['PHP']]);
        Resume::create(['user_id' => $user->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'PHP Dev',
            'description' => 'Please include a cover letter, portfolio, and references. Transcript required.',
            'required_skills' => ['PHP'],
            'country' => 'DE',
            'remote_type' => 'remote',
            'sponsorship_status' => 'supported',
        ]);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $r = $resp->json('readiness');
        $ids = array_column($r['checklist'], 'id');
        $this->assertContains('document_cover_letter', $ids);
        $this->assertContains('document_portfolio', $ids);
        $this->assertContains('document_references', $ids);
        $this->assertContains('document_transcript', $ids);

        $coverDoc = $this->findItem($r['checklist'], 'document_cover_letter');
        $this->assertSame('unknown', $coverDoc['status']);
        $this->assertStringContainsString('cover letter', strtolower(implode(' ', $coverDoc['evidence'] ?? [])));
    }

    public function test_progress_persistence_and_ownership(): void
    {
        $owner = User::factory()->create();
        $owner->profile()->create(['phone' => '1', 'location' => 'Berlin', 'country' => 'DE', 'summary' => 'x', 'skills' => ['PHP']]);
        Resume::create(['user_id' => $owner->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($owner);

        $job = $this->makeJob(['title' => 'PHP Dev', 'required_skills' => ['PHP'], 'country' => 'DE', 'remote_type' => 'remote', 'sponsorship_status' => 'supported']);
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft', 'cover_letter' => 'Hi'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        // Save progress
        $this->postJson("/api/v1/applications/{$appId}/readiness", ['completed_items' => ['profile_completeness', 'resume_available']], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('message', 'Checklist progress saved.');

        $prep = ApplicationPreparation::where('application_id', $appId)->first();
        $this->assertNotNull($prep);
        $this->assertContains('profile_completeness', $prep->content['readiness_checklist']['completed']);
        $this->assertContains('resume_available', $prep->content['readiness_checklist']['completed']);

        // Re-fetch readiness reflects stored progress
        $resp = $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(200);
        $profileItem = $this->findItem($resp->json('readiness.checklist'), 'profile_completeness');
        $this->assertTrue($profileItem['completed']);

        // Ownership enforcement
        $other = User::factory()->create();
        $this->actingAs($other);
        $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/applications/{$appId}/readiness", ['completed_items' => ['x']], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_job_level_readiness_with_application_id_loads_progress(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['phone' => '1', 'location' => 'Berlin', 'country' => 'DE', 'summary' => 'x', 'skills' => ['PHP']]);
        Resume::create(['user_id' => $user->id, 'original_name' => 'r.pdf', 'stored_path' => 'resumes/r.pdf', 'mime_type' => 'application/pdf', 'size' => 10]);
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Dev', 'required_skills' => ['PHP'], 'country' => 'DE', 'remote_type' => 'remote', 'sponsorship_status' => 'supported']);
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft', 'cover_letter' => 'Hi'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        $this->postJson("/api/v1/applications/{$appId}/readiness", ['completed_items' => ['cover_letter']], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}/readiness?application_id={$appId}", self::SPA_HEADERS)->assertStatus(200);
        $coverItem = $this->findItem($resp->json('readiness.checklist'), 'cover_letter');
        $this->assertTrue($coverItem['completed']);
    }

    public function test_regressions_applications_preparation_matching_eligibility_saved_searches_job_details(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Engineer', 'requirements' => 'PHP, Laravel.', 'required_skills' => ['PHP'], 'country' => 'US']);

        // Matching/recommended flow (before creating application, since recommended excludes applied by default)
        $rec = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $row = collect($rec->json('data'))->firstWhere('job.id', $job->id);
        $this->assertNotNull($row);
        $this->assertArrayHasKey('eligibility_assessment', $row['match']);

        // Job detail + readiness endpoint
        $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('job.title', 'PHP Engineer');
        $this->getJson("/api/v1/jobs/{$job->id}/readiness", self::SPA_HEADERS)->assertStatus(200)->assertJsonStructure(['readiness' => ['readiness_status', 'checklist']]);

        // Applications flow
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');
        $this->getJson("/api/v1/applications/{$appId}", self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('application.job_listing_id', $job->id);

        // Saved search flow
        $this->postJson('/api/v1/saved-searches', ['name' => 'Readiness Reg', 'criteria' => ['q' => 'PHP'], 'alerts_enabled' => false], self::SPA_HEADERS)->assertStatus(201);
        $this->assertSame(1, \App\Models\SavedSearch::where('user_id', $user->id)->count());
    }
}
