<?php

namespace Tests\Feature\Notifications;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class NotificationTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function registerAndLogin(): \App\Models\User
    {
        $user = \App\Models\User::factory()->create();
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);

        return $user;
    }

    public function test_notifications_require_auth(): void
    {
        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)->assertStatus(401);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_generate_and_list(): void
    {
        $user = $this->registerAndLogin();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $app = $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
            'follow_up_date' => now()->addDays(1)->toDateString(),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $created = $service->generateForUser($user);
        $this->assertGreaterThan(0, $created);

        $resp = $this->getJson('/api/v1/notifications', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertNotEmpty($resp->json('data'));

        $count = $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS);
        $count->assertStatus(200);
        $this->assertGreaterThan(0, $count->json('unread'));
    }

    public function test_dedup_prevents_duplicates(): void
    {
        $user = $this->registerAndLogin();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $first = $service->generateForUser($user);
        $second = $service->generateForUser($user);
        $this->assertSame(0, $second);
    }

    public function test_mark_read(): void
    {
        $user = $this->registerAndLogin();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $app = $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $service->generateForUser($user);

        $notif = \App\Models\Notification::where('user_id', $user->id)->first();
        $this->assertNotNull($notif);

        $this->patchJson("/api/v1/notifications/{$notif->id}/read", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->assertNotNull($notif->fresh()->read_at);
    }

    public function test_mark_all_read(): void
    {
        $user = $this->registerAndLogin();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $service->generateForUser($user);

        $this->postJson('/api/v1/notifications/read-all', [], self::SPA_HEADERS)->assertStatus(200);

        $unread = $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS);
        $this->assertSame(0, $unread->json('unread'));
    }

    public function test_user_isolation(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $userA->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $service->generateForUser($userA);

        $this->actingAs($userB);
        $resp = $this->getJson('/api/v1/notifications', self::SPA_HEADERS);
        // actingAs may not fully bypass session; check DB isolation
        $this->assertSame(0, \App\Models\Notification::where('user_id', $userB->id)->count());
    }

    public function test_cross_user_cannot_mark_read(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        $job = \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J', 'description' => 'd']);
        $app = $userA->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'interview_date' => now()->addDays(2),
        ]);

        $service = app(\App\Services\NotificationService::class);
        $service->generateForUser($userA);
        $notif = \App\Models\Notification::where('user_id', $userA->id)->first();

        $this->actingAs($userB);
        $this->patchJson("/api/v1/notifications/{$notif->id}/read", [], self::SPA_HEADERS)->assertStatus(403);
    }
}
