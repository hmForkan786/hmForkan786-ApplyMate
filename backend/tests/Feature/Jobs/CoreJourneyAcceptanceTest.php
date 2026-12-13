<?php

namespace Tests\Feature\Jobs;

use App\Models\Application;
use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\Profile;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Credential-free core product journey:
 *   Discover -> Assess -> Prepare -> Approve -> Export.
 *
 * Uses only synthetic data, the local mock AI provider and a faked worker HTTP
 * endpoint. No real AI credentials, Gmail OAuth, browser automation or external
 * network access is involved. Nothing is submitted outside the test.
 */
class CoreJourneyAcceptanceTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();
        config([
            'ai.default_provider' => 'mock',
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
    }

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function feed(): string
    {
        return '<?xml version="1.0"?><rss version="2.0"><channel><title>Jobs</title>'
            . '<item><title>PHP Engineer</title><link>https://example.com/jobs/core-1</link>'
            . '<description>Build and maintain PHP services with Laravel.</description>'
            . '</item></channel></rss>';
    }

    private function fakeServices(): void
    {
        Http::fake([
            'example.com/*' => Http::response($this->feed(), 200, ['Content-Type' => 'application/rss+xml']),
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [], 'manual_steps' => []],
            ], 200),
        ]);
    }

    public function test_complete_credential_free_journey(): void
    {
        $this->fakeServices();

        // 1. Discover: import a synthetic job twice; deduplication must keep one.
        $admin = User::factory()->create(['is_admin' => true]);
        $this->loginAs($admin);
        $source = JobSource::create([
            'name' => 'Synthetic RSS',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $first = $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertSame(1, $first->json('import.imported_count'));

        $second = $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertSame(0, $second->json('import.imported_count'));
        $this->assertSame(1, JobListing::where('title', 'PHP Engineer')->count());

        $job = JobListing::where('title', 'PHP Engineer')->firstOrFail();
        $this->assertSame('https://example.com/jobs/core-1', $job->source_url);

        // 2. Assess: use only supplied profile/qualification data.
        $seeker = User::factory()->create();
        $seeker->profile()->create([
            'summary' => 'Backend developer with PHP and Laravel experience.',
            'skills' => ['PHP', 'Laravel'],
            'country' => 'DE',
        ]);
        $this->actingAs($seeker);

        $detail = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200);
        $assessment = $detail->json('match.eligibility_assessment');
        $this->assertIsArray($assessment);
        $statuses = array_column($assessment, 'status');
        $this->assertContains('met', $statuses);
        foreach ($statuses as $status) {
            $this->assertContains($status, ['met', 'missing', 'unknown']);
        }

        $recommended = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertNotEmpty($recommended->json('data'));

        // 3. Prepare: default mock provider must produce a valid JSON draft.
        $created = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ], self::SPA_HEADERS)->assertStatus(201);
        $application = Application::findOrFail($created->json('application.id'));

        $prep = $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS)
            ->assertStatus(201);
        $content = $prep->json('preparation.content');
        $this->assertTrue($content['is_mock_draft']);
        $this->assertSame('mock', $content['generated_by_provider']);
        $this->assertStringContainsString('Mock-generated draft', $content['cover_letter']);
        $this->assertSame([], $content['skills_to_highlight'], 'Mock AI must not invent skills.');
        $this->assertSame([], $content['experience_bullets'], 'Mock AI must not invent history.');
        $this->assertNotEmpty($content['missing_info']);

        $readiness = $this->getJson("/api/v1/applications/{$application->id}/readiness", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertIsArray($readiness->json('readiness.checklist'));
        $workflow = $this->getJson("/api/v1/applications/{$application->id}/workflow", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertIsArray($workflow->json('workflow.steps'));

        // Review surface: execution must be prepared before confirmation.
        $this->postJson("/api/v1/applications/{$application->id}/execution/prepare", [], self::SPA_HEADERS)
            ->assertStatus(201);

        // 4. Approve: reject missing approval/evidence; never auto-submit.
        $rejected = $this->postJson("/api/v1/applications/{$application->id}/execution/confirm", [
            'explicit_user_confirmation' => false,
            'outcome' => 'submitted',
            'evidence' => 'Screenshot supplied',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertNotSame('submitted_confirmed', $rejected->json('execution.execution_status'));

        $noEvidence = $this->postJson("/api/v1/applications/{$application->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'submitted',
            'evidence' => '',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertNotSame('submitted_confirmed', $noEvidence->json('execution.execution_status'));

        $approved = $this->postJson("/api/v1/applications/{$application->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'submitted',
            'evidence' => 'Synthetic confirmation reference CORE-1',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('submitted_confirmed', $approved->json('execution.execution_status'));
        $this->assertSame('user_reported_unverified', $approved->json('execution.evidence_record.verification'));
        $this->assertNotSame('applied', $application->fresh()->status);

        // 5. Export: real binary documents tied to the same application/job.
        $pdf = $this->get("/api/v1/applications/{$application->id}/export/cover-letter/pdf", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertStringStartsWith('%PDF', $pdf->getContent());

        $docx = $this->get("/api/v1/applications/{$application->id}/export/cover-letter/docx", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertStringStartsWith('PK', $docx->getContent());

        $tmp = tempnam(sys_get_temp_dir(), 'applymate-core-docx-');
        file_put_contents($tmp, $docx->getContent());
        $zip = new \ZipArchive();
        $this->assertTrue($zip->open($tmp) === true);
        $documentXml = (string) $zip->getFromName('word/document.xml');
        $zip->close();
        unlink($tmp);
        $this->assertStringContainsString('Mock-generated draft', $documentXml);

        $this->assertDatabaseHas('application_preparations', [
            'user_id' => $seeker->id,
            'application_id' => $application->id,
            'job_listing_id' => $job->id,
        ]);
        $this->assertDatabaseHas('applications', [
            'id' => $application->id,
            'job_listing_id' => $job->id,
        ]);
    }

    public function test_preparation_without_profile_data_does_not_fabricate(): void
    {
        $seeker = User::factory()->create();
        $this->actingAs($seeker);
        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => 'General Role',
            'description' => 'General role.',
        ]);
        $application = $seeker->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);

        $resp = $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS)
            ->assertStatus(201);
        $content = $resp->json('preparation.content');
        $this->assertTrue($content['is_mock_draft']);
        $this->assertSame([], $content['skills_to_highlight']);
        $this->assertSame([], $content['experience_bullets']);
        $this->assertNotEmpty($content['missing_info']);
    }
}
