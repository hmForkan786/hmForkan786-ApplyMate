<?php

namespace Tests\Feature\SavedSearch;

use App\Models\JobListing;
use App\Models\Notification;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\SavedSearchAlertService;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.5: user-owned saved searches and in-app job alerts.
 * No paid AI calls, no email/push, no automatic application submission.
 */
class SavedSearchTest extends TestCase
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
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'sponsorship_status' => 'supported',
            'posted_at' => Carbon::now()->subDay(),
        ], $overrides));
    }

    public function test_saved_search_crud_and_ownership(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $this->loginAs($owner);

        $create = $this->postJson('/api/v1/saved-searches', [
            'name' => 'Remote PHP',
            'criteria' => ['q' => 'PHP', 'remote_type' => 'remote', 'sort' => 'newest'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
        ], self::SPA_HEADERS)->assertStatus(201)->assertJsonPath('saved_search.name', 'Remote PHP');

        $id = $create->json('saved_search.id');
        $this->assertDatabaseHas('saved_searches', ['id' => $id, 'user_id' => $owner->id, 'alerts_enabled' => 1]);

        $this->getJson('/api/v1/saved-searches', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'saved_searches')
            ->assertJsonPath('saved_searches.0.criteria.q', 'PHP');

        $this->getJson("/api/v1/saved-searches/{$id}", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved_search.id', $id);

        $this->putJson("/api/v1/saved-searches/{$id}", [
            'name' => 'Remote PHP Updated',
            'alerts_enabled' => false,
        ], self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('saved_search.name', 'Remote PHP Updated');

        $this->deleteJson("/api/v1/saved-searches/{$id}", [], self::SPA_HEADERS)->assertStatus(200);
        $this->assertDatabaseMissing('saved_searches', ['id' => $id]);

        // Ownership enforcement
        $owned = SavedSearch::create([
            'user_id' => $other->id,
            'name' => 'Other Search',
            'criteria' => ['q' => 'Go'],
        ]);
        $this->getJson("/api/v1/saved-searches/{$owned->id}", self::SPA_HEADERS)->assertStatus(403);
        $this->putJson("/api/v1/saved-searches/{$owned->id}", ['name' => 'X'], self::SPA_HEADERS)->assertStatus(403);
        $this->deleteJson("/api/v1/saved-searches/{$owned->id}", [], self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/saved-searches', self::SPA_HEADERS)->assertJsonCount(0, 'saved_searches');
    }

    public function test_filter_criteria_validation_and_restoration(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $this->postJson('/api/v1/saved-searches', [
            'name' => 'Bad',
            'criteria' => ['salary_min' => 90000, 'salary_max' => 10000],
        ], self::SPA_HEADERS)->assertStatus(422);

        $this->postJson('/api/v1/saved-searches', [
            'name' => 'Bad enum',
            'criteria' => ['remote_type' => 'space'],
        ], self::SPA_HEADERS)->assertStatus(422);

        $payload = [
            'q' => 'Laravel',
            'company' => 'Globex',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'hybrid',
            'employment_type' => 'contract',
            'sponsorship_status' => 'supported',
            'salary_min' => 50000,
            'salary_max' => 120000,
            'min_match_score' => 20,
            'published_within_days' => 30,
            'sort' => 'match_score',
        ];

        $resp = $this->postJson('/api/v1/saved-searches', [
            'name' => 'Full Criteria',
            'criteria' => $payload,
        ], self::SPA_HEADERS)->assertStatus(201);

        $criteria = $resp->json('saved_search.criteria');
        foreach ($payload as $k => $v) {
            $this->assertSame($v, $criteria[$k], "Criteria key {$k} not restored correctly");
        }
    }

    public function test_duplicate_saved_search_name_is_deduplicated(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $this->postJson('/api/v1/saved-searches', ['name' => 'My Search', 'criteria' => ['q' => 'PHP']], self::SPA_HEADERS)->assertStatus(201);
        $this->postJson('/api/v1/saved-searches', ['name' => 'My Search', 'criteria' => ['q' => 'Laravel']], self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('updated', true);

        $this->assertSame(1, SavedSearch::where('user_id', $user->id)->count());
        $this->assertSame('Laravel', SavedSearch::first()->criteria['q']);
    }

    public function test_alert_generates_notification_for_new_matching_job_and_respects_dedup_and_old_jobs(): void
    {
        $user = User::factory()->create();
        $search = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Remote PHP',
            'criteria' => ['q' => 'PHP', 'remote_type' => 'remote'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now(), // watermark: only jobs created after now
        ]);

        // Old job (created before watermark) must not trigger alert.
        $old = $this->makeJob(['title' => 'PHP Legacy', 'remote_type' => 'remote']);
        $old->forceFill(['created_at' => now()->subHours(2)])->save();

        $service = app(SavedSearchAlertService::class);
        $this->assertSame(0, $service->processSearch($search->fresh()));
        $this->assertSame(0, Notification::where('user_id', $user->id)->count());

        // New matching job triggers alert.
        $new = $this->makeJob(['title' => 'PHP New Role', 'remote_type' => 'remote']);
        $new->forceFill(['created_at' => now()->addMinute()])->save();

        $count = $service->processSearch($search->fresh());
        $this->assertSame(1, $count);
        $this->assertSame(1, Notification::where('user_id', $user->id)->where('type', 'job_alert')->count());

        $notif = Notification::where('user_id', $user->id)->first();
        $this->assertSame('job_alert:'.$search->id.':'.$new->id, $notif->dedup_key);
        $this->assertNull($notif->application_id);

        // Duplicate prevention: same job/search not alerted again.
        $this->assertSame(0, $service->processSearch($search->fresh()));
        $this->assertSame(1, Notification::where('user_id', $user->id)->count());
    }

    public function test_alert_enable_disable_frequency_and_scheduler_due_processing(): void
    {
        $user = User::factory()->create();

        $disabled = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Disabled',
            'criteria' => ['q' => 'PHP'],
            'alerts_enabled' => false,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now()->subDay(),
        ]);
        $enabled = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Enabled',
            'criteria' => ['q' => 'PHP'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now()->subMinutes(90), // due
        ]);
        $notDue = SavedSearch::create([
            'user_id' => $user->id,
            'name' => 'Not due',
            'criteria' => ['q' => 'PHP'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now()->subMinutes(10), // not due
        ]);

        $job = $this->makeJob(['title' => 'PHP Developer']);
        $job->forceFill(['created_at' => now()])->save();

        $service = app(SavedSearchAlertService::class);
        $total = $service->processAllDue();

        $this->assertSame(1, $total);
        $this->assertSame(1, Notification::where('user_id', $user->id)->where('dedup_key', 'job_alert:'.$enabled->id.':'.$job->id)->count());
        $this->assertSame(0, Notification::where('user_id', $user->id)->where('dedup_key', 'job_alert:'.$disabled->id.':'.$job->id)->count());
        $this->assertSame(0, Notification::where('user_id', $user->id)->where('dedup_key', 'job_alert:'.$notDue->id.':'.$job->id)->count());

        $this->assertNotNull($enabled->fresh()->last_alerted_at);
    }

    public function test_alerts_respect_user_isolation_and_existing_notifications(): void
    {
        $u1 = User::factory()->create();
        $u2 = User::factory()->create();

        $s1 = SavedSearch::create(['user_id' => $u1->id, 'name' => 'S1', 'criteria' => ['q' => 'PHP'], 'alerts_enabled' => true, 'alert_frequency_minutes' => 60, 'last_alerted_at' => now()->subDay()]);
        $s2 = SavedSearch::create(['user_id' => $u2->id, 'name' => 'S2', 'criteria' => ['q' => 'PHP'], 'alerts_enabled' => true, 'alert_frequency_minutes' => 60, 'last_alerted_at' => now()->subDay()]);

        $job = $this->makeJob(['title' => 'PHP Developer']);
        $job->forceFill(['created_at' => now()])->save();

        // Existing notification for u1 should remain untouched.
        Notification::create([
            'user_id' => $u1->id,
            'type' => 'interview_upcoming',
            'title' => 'Existing',
            'message' => 'Existing reminder',
            'dedup_key' => 'existing_1',
        ]);

        app(SavedSearchAlertService::class)->processAllDue();

        $this->assertSame(1, Notification::where('user_id', $u1->id)->where('type', 'job_alert')->count());
        $this->assertSame(1, Notification::where('user_id', $u2->id)->where('type', 'job_alert')->count());
        $this->assertDatabaseHas('notifications', ['user_id' => $u1->id, 'dedup_key' => 'existing_1', 'type' => 'interview_upcoming']);
    }

    public function test_existing_job_search_and_notifications_behavior_preserved(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Role']);
        $this->getJson('/api/v1/jobs?q=PHP', self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('data.0.id', $job->id);
        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->assertStatus(200);
    }
}
