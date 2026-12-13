<?php

namespace Tests\Feature\Notifications;

use App\Http\Middleware\TrackRuntimeActivity;
use App\Models\JobListing;
use App\Models\Notification;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\SavedSearchAlertService;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Contract consumed by the dedicated Notification Inbox page.
 *
 * No backend source is changed here: these tests pin the existing owner-scoped
 * list, unread-count, individual read and read-all APIs, plus compatibility
 * with alerts produced by SavedSearchAlertService.
 */
class NotificationInboxContractTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();

        // Several requests are intentionally made in one test. Exclude only
        // the unrelated runtime tracker's atomic file write.
        $this->withoutMiddleware(TrackRuntimeActivity::class);
    }

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function switchTo(User $user): void
    {
        $this->app['auth']->forgetGuards();
        $this->flushSession();
        $this->actingAs($user, 'web');
    }

    private function makeJob(string $title = 'Synthetic PHP Engineer'): JobListing
    {
        return JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => $title,
            'description' => 'Synthetic job used only for notification inbox tests.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'sponsorship_status' => 'unknown',
            'posted_at' => Carbon::now()->subDay(),
        ]);
    }

    private function makeNotification(User $user, string $dedupKey, ?JobListing $job = null, bool $read = false): Notification
    {
        return Notification::create([
            'user_id' => $user->id,
            'type' => 'job_alert',
            'title' => 'New job matches: Synthetic search',
            'message' => 'Synthetic notification for inbox contract testing.',
            'job_listing_id' => $job?->id,
            'dedup_key' => $dedupKey,
            'read_at' => $read ? now() : null,
        ]);
    }

    public function test_owner_can_list_paginated_notifications_with_job_relation(): void
    {
        $owner = User::factory()->create();
        $job = $this->makeJob();
        $this->makeNotification($owner, 'inbox-1', $job);
        $this->makeNotification($owner, 'inbox-2', null, true);
        $this->loginAs($owner);

        $response = $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(2, 'data')
            ->assertJsonPath('per_page', 20)
            ->assertJsonPath('current_page', 1)
            ->assertJsonPath('last_page', 1)
            ->assertJsonPath('total', 2);

        $this->assertSame($job->id, $response->json('data.0.job_listing.id'));
        $this->assertSame('Synthetic PHP Engineer', $response->json('data.0.job_listing.title'));
        $this->assertNotNull($response->json('data.0.created_at'));
    }

    public function test_another_user_cannot_see_owner_notifications(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $this->makeNotification($owner, 'inbox-owner-only', $this->makeJob());
        $this->switchTo($other);

        $response = $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(0, 'data')
            ->assertJsonPath('total', 0);

        $this->assertSame(0, $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->json('unread'));
        $this->assertSame(0, $response->json('total'));
    }

    public function test_owner_can_mark_own_notification_read(): void
    {
        $owner = User::factory()->create();
        $notification = $this->makeNotification($owner, 'inbox-mark-read');
        $this->loginAs($owner);

        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 1);

        $response = $this->patchJson("/api/v1/notifications/{$notification->id}/read", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->assertNotNull($response->json('notification.read_at'));
        $this->assertNotNull($notification->fresh()->read_at);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 0);
    }

    public function test_another_user_cannot_mark_owner_notification_read(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $notification = $this->makeNotification($owner, 'inbox-cross-user-read');
        $this->switchTo($other);

        $this->patchJson("/api/v1/notifications/{$notification->id}/read", [], self::SPA_HEADERS)
            ->assertStatus(403);

        $this->assertNull($notification->fresh()->read_at);
    }

    public function test_read_all_is_owner_scoped_and_unread_count_updates(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $ownerNotification = $this->makeNotification($owner, 'inbox-owner-unread');
        $this->makeNotification($owner, 'inbox-owner-read', null, true);
        $otherNotification = $this->makeNotification($other, 'inbox-other-unread');

        $this->switchTo($other);
        $this->postJson('/api/v1/notifications/read-all', [], self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 0);

        $this->assertNull($ownerNotification->fresh()->read_at);
        $this->assertNotNull($otherNotification->fresh()->read_at);

        $this->switchTo($owner);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 1);

        $this->postJson('/api/v1/notifications/read-all', [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('message', 'All notifications marked as read.');

        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 0);
        $this->assertNotNull($ownerNotification->fresh()->read_at);
    }

    public function test_anonymous_access_is_rejected_for_all_inbox_apis(): void
    {
        $user = User::factory()->create();
        $notification = $this->makeNotification($user, 'inbox-anonymous');

        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)->assertStatus(401);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->assertStatus(401);
        $this->patchJson("/api/v1/notifications/{$notification->id}/read", [], self::SPA_HEADERS)->assertStatus(401);
        $this->postJson('/api/v1/notifications/read-all', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_empty_notification_state_works(): void
    {
        $owner = User::factory()->create();
        $this->loginAs($owner);

        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(0, 'data')
            ->assertJsonPath('total', 0);

        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 0);
    }

    public function test_invalid_notification_id_is_handled_safely(): void
    {
        $owner = User::factory()->create();
        $this->loginAs($owner);

        $this->patchJson('/api/v1/notifications/999999/read', [], self::SPA_HEADERS)
            ->assertStatus(404);
    }

    public function test_saved_search_alert_appears_in_the_inbox(): void
    {
        $owner = User::factory()->create();
        $search = SavedSearch::create([
            'user_id' => $owner->id,
            'name' => 'Inbox PHP alerts',
            'criteria' => ['q' => 'PHP', 'remote_type' => 'remote'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now()->subMinute(),
        ]);
        $job = $this->makeJob('Remote PHP Inbox Role');
        $job->forceFill(['created_at' => now()->subSeconds(30)])->save();

        $created = app(SavedSearchAlertService::class)->processSearch($search->fresh());
        $this->assertSame(1, $created);

        $this->switchTo($owner);
        $response = $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'data')
            ->assertJsonPath('data.0.type', 'job_alert')
            ->assertJsonPath('data.0.job_listing.id', $job->id)
            ->assertJsonPath('data.0.job_listing.title', 'Remote PHP Inbox Role');

        $this->assertSame('job_alert:'.$search->id.':'.$job->id, $response->json('data.0.dedup_key'));
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('unread', 1);
    }
}
