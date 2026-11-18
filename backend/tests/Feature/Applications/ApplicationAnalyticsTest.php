<?php

namespace Tests\Feature\Applications;

use App\Models\Application;
use App\Models\JobListing;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 5.2: Application analytics.
 */
class ApplicationAnalyticsTest extends TestCase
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

    public function test_zero_data_returns_insufficient_data(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $resp = $this->getJson('/api/v1/analytics/applications', self::SPA_HEADERS)->assertStatus(200);
        $a = $resp->json();
        $this->assertTrue($a['insufficient_data']);
        $this->assertSame(0, $a['total_applications']);
        $this->assertNull($a['interview_rate']);
        $this->assertNull($a['offer_rate']);
        $this->assertNull($a['rejection_rate']);
        $this->assertNull($a['response_rate']);
        $this->assertArrayHasKey('definitions', $a);
    }

    public function test_aggregation_and_status_calculations(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob();
        // Create applications with various statuses
        $a1 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        $job2 = $this->makeJob(['title' => 'Job2']);
        $a2 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job2->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        \App\Models\Application::find($a2)->update(['status' => 'applied', 'applied_date' => now()->toDateString()]);
        $job3 = $this->makeJob(['title' => 'Job3']);
        $a3 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job3->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        \App\Models\Application::find($a3)->update(['status' => 'interview', 'interview_date' => now()->addDay()]);
        $job4 = $this->makeJob(['title' => 'Job4']);
        $a4 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job4->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        \App\Models\Application::find($a4)->update(['status' => 'offer']);
        $job5 = $this->makeJob(['title' => 'Job5']);
        $a5 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job5->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        \App\Models\Application::find($a5)->update(['status' => 'rejected']);

        $resp = $this->getJson('/api/v1/analytics/applications', self::SPA_HEADERS)->assertStatus(200);
        $a = $resp->json();
        $this->assertFalse($a['insufficient_data']);
        $this->assertSame(5, $a['total_applications']);
        $this->assertSame(1, $a['by_status']['draft']);
        $this->assertSame(1, $a['by_status']['applied']);
        $this->assertSame(1, $a['by_status']['interview']);
        $this->assertSame(1, $a['by_status']['offer']);
        $this->assertSame(1, $a['by_status']['rejected']);
        $this->assertSame(2, $a['interview_count']); // interview + offer (offer implies interview)
        $this->assertSame(1, $a['offer_count']);
        $this->assertSame(1, $a['rejected_count']);
        $this->assertEquals(40.0, $a['interview_rate']);
        $this->assertEquals(20.0, $a['offer_rate']);
        $this->assertEquals(20.0, $a['rejection_rate']);
        $this->assertEquals(80.0, $a['response_rate']); // 4 moved beyond draft
    }

    public function test_date_range_filtering(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob();
        // Old application
        $old = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');
        \App\Models\Application::find($old)->update(['created_at' => now()->subDays(60)]);

        // Recent application
        $recent = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->json('application.id');

        $from = now()->subDays(30)->toDateString();
        $to = now()->toDateString();
        $resp = $this->getJson("/api/v1/analytics/applications?from={$from}&to={$to}", self::SPA_HEADERS)->assertStatus(200);
        $a = $resp->json();
        $this->assertSame(1, $a['total_applications']);
        $this->assertSame($from, $a['date_range']['from']);
        $this->assertSame($to, $a['date_range']['to']);
    }

    public function test_user_isolation(): void
    {
        $userA = User::factory()->create();
        $userB = User::factory()->create();
        $job = $this->makeJob();

        $this->actingAs($userA);
        $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS)->assertStatus(201);

        $this->actingAs($userB);
        $resp = $this->getJson('/api/v1/analytics/applications', self::SPA_HEADERS)->assertStatus(200);
        $a = $resp->json();
        $this->assertSame(0, $a['total_applications']);
        $this->assertTrue($a['insufficient_data']);
    }

    public function test_regressions_applications_dashboard_workflow_notifications_saved_searches(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);
        $this->loginAs($user);

        $job = $this->makeJob(['title' => 'PHP Engineer', 'required_skills' => ['PHP'], 'country' => 'US']);

        // Matching/recommended (before creating application)
        $rec = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $this->assertNotNull(collect($rec->json('data'))->firstWhere('job.id', $job->id));

        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');

        // Dashboard
        $this->getJson('/api/v1/dashboard', self::SPA_HEADERS)->assertStatus(200);
        // Analytics
        $this->getJson('/api/v1/analytics/applications', self::SPA_HEADERS)->assertStatus(200);
        // Workflow
        $this->getJson("/api/v1/applications/{$appId}/workflow", self::SPA_HEADERS)->assertStatus(200);
        // Readiness
        $this->getJson("/api/v1/applications/{$appId}/readiness", self::SPA_HEADERS)->assertStatus(200);
        // Saved searches
        $this->postJson('/api/v1/saved-searches', ['name' => 'Analytics Reg', 'criteria' => ['q' => 'PHP'], 'alerts_enabled' => false], self::SPA_HEADERS)->assertStatus(201);
        // Notifications
        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/notifications/unread-count', self::SPA_HEADERS)->assertStatus(200);
    }
}
