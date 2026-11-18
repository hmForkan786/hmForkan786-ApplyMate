<?php

namespace Tests\Feature\Jobs;

use App\Models\Application;
use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\SavedSearchAlertService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.7: Job lifecycle classification, expiry handling, and freshness.
 *
 * - Classifies Active, Expired, Past application deadline, Missing/unknown expiry from existing dates.
 * - Excludes expired/past-deadline from active discovery/recommendations/alerts by default.
 * - Supports explicit include_expired option. Never deletes jobs or breaks historical applications.
 * - Freshness derived from actual timestamps only; failed source imports never mark jobs expired.
 */
class JobLifecycleTest extends TestCase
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
            'location' => 'Remote',
        ], $overrides));
    }

    public function test_lifecycle_classification_and_freshness_indicators(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $source = JobSource::create([
            'name' => 'Import Source',
            'type' => 'rss',
            'last_success_at' => now()->subHours(6),
            'last_imported_at' => now()->subHours(2),
            'last_import_status' => 'failed',
            'health_status' => 'unhealthy',
            'consecutive_failures' => 4,
        ]);

        $active = $this->makeJob(['title' => 'Active', 'expires_at' => now()->addDays(10)->toDateString(), 'application_deadline' => now()->addDays(5)->toDateString(), 'job_source_id' => $source->id, 'posted_at' => now()->subDay()]);
        $expired = $this->makeJob(['title' => 'Expired', 'expires_at' => now()->subDay()->toDateString()]);
        $pastDeadline = $this->makeJob(['title' => 'Past Deadline', 'application_deadline' => now()->subDay()->toDateString()]);
        $unknown = $this->makeJob(['title' => 'Unknown Expiry']);

        $this->assertSame('active', $active->fresh()->lifecycle_status);
        $this->assertSame('expired', $expired->fresh()->lifecycle_status);
        $this->assertSame('past_deadline', $pastDeadline->fresh()->lifecycle_status);
        $this->assertSame('unknown_expiry', $unknown->fresh()->lifecycle_status);

        $resp = $this->getJson("/api/v1/jobs/{$active->id}", self::SPA_HEADERS)->assertStatus(200);
        $resp->assertJsonPath('job.lifecycle_status', 'active')
            ->assertJsonPath('job.lifecycle_label', 'Active')
            ->assertJsonPath('job.is_active_listing', true);
        $this->assertNotNull($resp->json('job.freshness.last_seen_at'));
        $this->assertSame($source->last_success_at?->toISOString(), $resp->json('job.freshness.source_last_success_at'));
        $this->assertSame($source->last_imported_at?->toISOString(), $resp->json('job.freshness.source_last_imported_at'));

        $this->getJson("/api/v1/jobs/{$expired->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.lifecycle_status', 'expired')->assertJsonPath('job.is_active_listing', false);
        $this->getJson("/api/v1/jobs/{$pastDeadline->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.lifecycle_status', 'past_deadline')->assertJsonPath('job.lifecycle_label', 'Past application deadline')->assertJsonPath('job.is_active_listing', false);
        $this->getJson("/api/v1/jobs/{$unknown->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.lifecycle_status', 'unknown_expiry')->assertJsonPath('job.is_active_listing', true);
    }

    public function test_failed_import_does_not_mark_jobs_expired(): void
    {
        $source = JobSource::create([
            'name' => 'Flaky Source',
            'type' => 'rss',
            'last_import_status' => 'failed',
            'health_status' => 'unhealthy',
            'consecutive_failures' => 5,
            'last_success_at' => now()->subDays(10),
            'error_summary' => 'network timeout',
        ]);

        $job = $this->makeJob([
            'job_source_id' => $source->id,
            'title' => 'Still Open',
            'expires_at' => now()->addDays(7)->toDateString(),
        ]);

        $fresh = $job->fresh()->load('source');
        $this->assertSame('active', $fresh->lifecycle_status);
        $this->assertSame('failed', $fresh->source->last_import_status);
        $this->assertTrue($fresh->is_active_listing);
    }

    public function test_jobs_discovery_excludes_expired_and_past_deadline_by_default_and_can_include_explicitly(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $active = $this->makeJob(['title' => 'Active Role', 'expires_at' => now()->addDay()->toDateString()]);
        $expired = $this->makeJob(['title' => 'Expired Role', 'expires_at' => now()->subDay()->toDateString()]);
        $pastDeadline = $this->makeJob(['title' => 'Past Deadline Role', 'application_deadline' => now()->subDay()->toDateString()]);
        $unknown = $this->makeJob(['title' => 'Unknown Role']);

        $default = $this->getJson('/api/v1/jobs?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $ids = collect($default->json('data'))->pluck('id')->all();
        $this->assertContains($active->id, $ids);
        $this->assertContains($unknown->id, $ids);
        $this->assertNotContains($expired->id, $ids);
        $this->assertNotContains($pastDeadline->id, $ids);

        $included = $this->getJson('/api/v1/jobs?per_page=50&include_expired=1', self::SPA_HEADERS)->assertStatus(200);
        $idsInc = collect($included->json('data'))->pluck('id')->all();
        $this->assertContains($active->id, $idsInc);
        $this->assertContains($unknown->id, $idsInc);
        $this->assertContains($expired->id, $idsInc);
        $this->assertContains($pastDeadline->id, $idsInc);
    }

    public function test_recommended_excludes_expired_and_past_deadline_by_default_and_can_include_explicitly(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'US']);
        $this->loginAs($user);

        $active = $this->makeJob(['title' => 'PHP Active', 'requirements' => 'PHP', 'expires_at' => now()->addDay()->toDateString()]);
        $expired = $this->makeJob(['title' => 'PHP Expired', 'requirements' => 'PHP', 'expires_at' => now()->subDay()->toDateString()]);
        $pastDeadline = $this->makeJob(['title' => 'PHP Past Deadline', 'requirements' => 'PHP', 'application_deadline' => now()->subDay()->toDateString()]);
        $unknown = $this->makeJob(['title' => 'PHP Unknown', 'requirements' => 'PHP']);

        $default = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $ids = collect($default->json('data'))->pluck('job.id')->all();
        $this->assertContains($active->id, $ids);
        $this->assertContains($unknown->id, $ids);
        $this->assertNotContains($expired->id, $ids);
        $this->assertNotContains($pastDeadline->id, $ids);

        $included = $this->getJson('/api/v1/jobs/recommended?per_page=50&include_expired=1', self::SPA_HEADERS)->assertStatus(200);
        $idsInc = collect($included->json('data'))->pluck('job.id')->all();
        $this->assertContains($expired->id, $idsInc);
        $this->assertContains($pastDeadline->id, $idsInc);
    }

    public function test_historical_applications_preserved_for_expired_jobs(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'Will Expire', 'expires_at' => now()->addDay()->toDateString()]);
        $appResp = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->assertStatus(201);
        $appId = $appResp->json('application.id');

        // Mark/listing becomes expired by date; record must remain and relationship intact.
        $job->update(['expires_at' => now()->subDays(5)->toDateString()]);
        $this->assertSame('expired', $job->fresh()->lifecycle_status);
        $this->assertDatabaseHas('applications', ['id' => $appId, 'job_listing_id' => $job->id, 'user_id' => $user->id]);

        $detail = $this->getJson("/api/v1/applications/{$appId}", self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($job->id, $detail->json('application.job_listing_id'));
        $this->assertNotNull($detail->json('application.job_listing'));
        $this->assertSame('expired', $detail->json('application.job_listing.lifecycle_status'));
    }

    public function test_saved_searches_and_job_alerts_respect_lifecycle_and_regressions(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        // Saved search CRUD/criteria still works and can persist include_expired.
        $create = $this->postJson('/api/v1/saved-searches', [
            'name' => 'Lifecycle Search',
            'criteria' => ['q' => 'PHP', 'include_expired' => true],
            'alerts_enabled' => false,
        ], self::SPA_HEADERS)->assertStatus(201)->assertJsonPath('saved_search.criteria.include_expired', true);

        $searchId = $create->json('saved_search.id');
        $this->getJson('/api/v1/saved-searches', self::SPA_HEADERS)->assertStatus(200)->assertJsonCount(1, 'saved_searches');

        // Alerts: by default exclude expired/past-deadline new jobs.
        $search = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Alert Search',
            'criteria' => ['q' => 'PHP'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now(),
        ]);

        $expiredNew = $this->makeJob(['title' => 'PHP Expired New', 'expires_at' => now()->subDay()->toDateString()]);
        $expiredNew->forceFill(['created_at' => now()->addMinute()])->save();
        $pastNew = $this->makeJob(['title' => 'PHP Past Deadline New', 'application_deadline' => now()->subDay()->toDateString()]);
        $pastNew->forceFill(['created_at' => now()->addMinute()])->save();
        $activeNew = $this->makeJob(['title' => 'PHP Active New', 'expires_at' => now()->addDays(5)->toDateString()]);
        $activeNew->forceFill(['created_at' => now()->addMinute()])->save();

        $service = app(SavedSearchAlertService::class);
        $count = $service->processSearch($search->fresh());
        $this->assertSame(1, $count);
        $this->assertDatabaseHas('notifications', ['user_id' => $user->id, 'type' => 'job_alert', 'dedup_key' => 'job_alert:'.$search->id.':'.$activeNew->id]);
        $this->assertDatabaseMissing('notifications', ['user_id' => $user->id, 'dedup_key' => 'job_alert:'.$search->id.':'.$expiredNew->id]);
        $this->assertDatabaseMissing('notifications', ['user_id' => $user->id, 'dedup_key' => 'job_alert:'.$search->id.':'.$pastNew->id]);

        // Explicit include_expired criteria allows alerting on inactive listings.
        $searchInc = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Alert Include Expired',
            'criteria' => ['q' => 'PHP', 'include_expired' => true],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            // Watermark after previously created jobs so only the next new job is considered.
            'last_alerted_at' => now()->addMinutes(2),
        ]);
        $expiredNew2 = $this->makeJob(['title' => 'PHP Expired New 2', 'expires_at' => now()->subDay()->toDateString()]);
        $expiredNew2->forceFill(['created_at' => now()->addMinutes(3)])->save();
        $countInc = $service->processSearch($searchInc->fresh());
        $this->assertSame(1, $countInc);
        $this->assertDatabaseHas('notifications', ['user_id' => $user->id, 'dedup_key' => 'job_alert:'.$searchInc->id.':'.$expiredNew2->id]);
    }
}
