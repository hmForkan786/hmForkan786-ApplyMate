<?php

namespace Tests\Feature\SavedSearch;

use App\Models\Application;
use App\Models\FollowUpDraft;
use App\Models\JobListing;
use App\Models\Notification;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\Email\EmailFollowUpService;
use App\Services\SavedSearchAlertService;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Saved search execution -> alert -> job navigation -> follow-up draft.
 * Credential-free: the local mock provider drafts the e-mail content. Nothing
 * is sent and no application is submitted.
 */
class SavedSearchAlertFollowupTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();
        config(['ai.default_provider' => 'mock']);
    }

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    public function test_saved_search_execution_creates_owned_alert_with_job_link_and_no_duplicates(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $this->loginAs($owner);

        $created = $this->postJson('/api/v1/saved-searches', [
            'name' => 'Remote PHP roles',
            'criteria' => ['q' => 'PHP', 'remote_type' => 'remote'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
        ], self::SPA_HEADERS)->assertStatus(201);
        $search = SavedSearch::findOrFail($created->json('saved_search.id'));

        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => 'Remote PHP Engineer',
            'description' => 'PHP and Laravel work.',
            'remote_type' => 'remote',
            'posted_at' => Carbon::now()->subDay(),
        ]);
        $job->forceFill(['created_at' => now()->addMinute()])->save();

        $service = app(SavedSearchAlertService::class);
        $this->assertSame(1, $service->processSearch($search->fresh()));
        $this->assertSame(0, $service->processSearch($search->fresh()), 'Duplicate alerts must be suppressed.');

        $alert = Notification::where('user_id', $owner->id)->where('type', 'job_alert')->firstOrFail();
        $this->assertSame($job->id, $alert->job_listing_id);
        $this->assertSame('job_alert:'.$search->id.':'.$job->id, $alert->dedup_key);

        $response = $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('data.0.job_listing_id', $job->id)
            ->assertJsonPath('data.0.job_listing.id', $job->id)
            ->assertJsonPath('data.0.job_listing.title', 'Remote PHP Engineer');

        // The other user cannot see or mutate the owner's alert.
        $this->actingAs($other);
        $this->getJson('/api/v1/notifications', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(0, 'data');
        $this->patchJson("/api/v1/notifications/{$alert->id}/read", [], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_follow_up_draft_is_mock_generated_editable_and_never_sent(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => 'Laravel Engineer',
            'description' => 'Build Laravel services.',
        ]);
        $application = $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'interview',
        ]);

        $generated = $this->postJson("/api/v1/applications/{$application->id}/follow-up", [], self::SPA_HEADERS)
            ->assertStatus(201);
        $draft = $generated->json('draft');
        $this->assertSame('saved_draft', $draft['status']);
        $this->assertTrue($draft['draft_only']);
        $this->assertNull($draft['sent_at']);
        $this->assertStringContainsString('Mock-generated draft', $draft['subject'].' '.$draft['body']);
        $this->assertDatabaseHas('follow_up_drafts', [
            'application_id' => $application->id,
            'user_id' => $user->id,
        ]);

        $edited = $this->patchJson("/api/v1/applications/{$application->id}/follow-up", [
            'subject' => 'Thank you for the interview',
            'body' => 'Synthetic edited draft body.',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('Thank you for the interview', $edited->json('draft.subject'));
        $this->assertSame('saved_draft', $edited->json('draft.status'));
        $this->assertNull($edited->json('draft.sent_at'));

        $shown = $this->getJson("/api/v1/applications/{$application->id}/follow-up", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertSame('Synthetic edited draft body.', $shown->json('draft.body'));
        $this->assertTrue($shown->json('draft.draft_only'));
        $this->assertNull($shown->json('draft.sent_at'));
        $this->assertSame(1, FollowUpDraft::where('application_id', $application->id)->count());
    }

    public function test_follow_up_generation_uses_only_supplied_data_and_reports_missing_information(): void
    {
        $user = User::factory()->create(['name' => 'Synthetic User']);
        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => 'Remote PHP Engineer',
            'description' => 'Build APIs.',
        ]);
        $application = $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
        ]);

        $result = app(EmailFollowUpService::class)->generate($user, $application, null);
        $this->assertTrue($result['draft_only']);
        $this->assertNotEmpty($result['subject']);
        $this->assertStringContainsString('Mock-generated draft', $result['body']);
        $this->assertNotEmpty($result['missing_information']);
        $this->assertStringNotContainsString('Synthetic User', $result['body'], 'Mock draft must not invent or restate personal facts.');
    }

    public function test_follow_up_draft_is_application_owner_scoped(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => 'Engineer',
            'description' => 'Work.',
        ]);
        $application = $owner->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);
        $this->actingAs($other);

        $this->getJson("/api/v1/applications/{$application->id}/follow-up", self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/applications/{$application->id}/follow-up", [], self::SPA_HEADERS)->assertStatus(403);
        $this->patchJson("/api/v1/applications/{$application->id}/follow-up", ['body' => 'x'], self::SPA_HEADERS)->assertStatus(403);
    }
}
