<?php

namespace Tests\Feature\SavedSearch;

use App\Http\Middleware\TrackRuntimeActivity;
use App\Models\Application;
use App\Models\JobListing;
use App\Models\Notification;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\SavedSearchAlertService;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Mail;
use Mockery;
use RuntimeException;
use Tests\TestCase;

/**
 * Focused contract for the authenticated "Check Now" saved-search alert action.
 *
 * The HTTP layer must remain a thin wrapper over SavedSearchAlertService:
 * it reports the service's actual created-notification count and does not
 * introduce email, push, Gmail or application-submission behaviour.
 */
class SavedSearchManualAlertCheckTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();

        // This focused contract issues several requests in one test. The
        // unrelated Runtime Activity tracker uses an atomic file replace that
        // can race on back-to-back test requests; exclude only that middleware.
        $this->withoutMiddleware(TrackRuntimeActivity::class);
    }

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeSavedSearch(User $user, array $overrides = []): SavedSearch
    {
        return SavedSearch::create(array_merge([
            'user_id' => $user->id,
            'name' => 'Remote PHP check',
            'criteria' => ['q' => 'PHP', 'remote_type' => 'remote'],
            'alerts_enabled' => true,
            'alert_frequency_minutes' => 60,
            'last_alerted_at' => now()->subMinute(),
        ], $overrides));
    }

    private function makeJob(string $title): JobListing
    {
        $job = JobListing::create([
            'company_name' => 'Synthetic Corp',
            'title' => $title,
            'description' => 'Synthetic PHP and Laravel role for alert tests.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'sponsorship_status' => 'unknown',
            'posted_at' => Carbon::now()->subDay(),
        ]);

        // Keep the watermark boundary deterministic even when tests run within
        // the same database timestamp second.
        $job->forceFill(['created_at' => now()->subSeconds(30)])->save();

        return $job;
    }

    public function test_authenticated_owner_can_check_and_receives_actual_created_count(): void
    {
        Mail::fake();
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner);
        $job = $this->makeJob('PHP Manual Check Engineer');
        $this->loginAs($owner);

        $response = $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(201)
            ->assertJsonPath('alerts_created', 1)
            ->assertJsonPath('saved_search.id', $search->id)
            ->assertJsonPath('saved_search.alerts_enabled', true);

        $this->assertSame('1 new in-app alert created.', $response->json('message'));
        $this->assertNotNull($response->json('saved_search.last_alerted_at'));
        $this->assertNotNull($search->fresh()->last_alerted_at);
        $this->assertDatabaseHas('notifications', [
            'user_id' => $owner->id,
            'type' => 'job_alert',
            'job_listing_id' => $job->id,
            'dedup_key' => 'job_alert:'.$search->id.':'.$job->id,
        ]);
        $this->assertSame(1, Notification::where('user_id', $owner->id)->where('type', 'job_alert')->count());
        $this->assertSame(0, Application::count());
        Mail::assertNothingSent();
    }

    public function test_endpoint_reports_service_count_not_total_matching_jobs(): void
    {
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner);
        $this->makeJob('PHP Matching Job One');
        $this->makeJob('PHP Matching Job Two');
        $this->loginAs($owner);

        $service = Mockery::mock(SavedSearchAlertService::class);
        $service->shouldReceive('processSearch')
            ->once()
            ->with(Mockery::on(fn ($value): bool => $value instanceof SavedSearch && $value->id === $search->id))
            ->andReturn(7);
        $this->app->instance(SavedSearchAlertService::class, $service);

        $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(201)
            ->assertJsonPath('alerts_created', 7);

        // Seven is the service's created-alert count; no notifications were
        // fabricated by the controller and no email was sent.
        $this->assertSame(0, Notification::count());
    }

    public function test_repeated_checks_do_not_create_duplicate_alerts(): void
    {
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner);
        $first = $this->makeJob('PHP First Role');
        $second = $this->makeJob('PHP Second Role');
        $this->loginAs($owner);

        $firstResponse = $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(201)
            ->assertJsonPath('alerts_created', 2);
        $this->assertSame('2 new in-app alerts created.', $firstResponse->json('message'));

        $secondResponse = $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(201)
            ->assertJsonPath('alerts_created', 0);
        $this->assertSame('No new alerts created.', $secondResponse->json('message'));

        $this->assertSame(2, Notification::where('user_id', $owner->id)->where('type', 'job_alert')->count());
        $this->assertDatabaseHas('notifications', ['dedup_key' => 'job_alert:'.$search->id.':'.$first->id]);
        $this->assertDatabaseHas('notifications', ['dedup_key' => 'job_alert:'.$search->id.':'.$second->id]);
    }

    public function test_another_user_cannot_check_the_owners_saved_search(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $search = $this->makeSavedSearch($owner);
        $this->makeJob('PHP Private Role');
        $this->loginAs($other);

        $service = Mockery::mock(SavedSearchAlertService::class);
        $service->shouldNotReceive('processSearch');
        $this->app->instance(SavedSearchAlertService::class, $service);

        $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(403);

        $this->assertSame(0, Notification::count());
    }

    public function test_anonymous_access_is_rejected(): void
    {
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner);

        $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(401);

        $this->assertSame(0, Notification::count());
    }

    public function test_invalid_saved_search_returns_not_found(): void
    {
        $owner = User::factory()->create();
        $this->loginAs($owner);

        $this->postJson('/api/v1/saved-searches/999999/check', [], self::SPA_HEADERS)
            ->assertStatus(404);
    }

    public function test_disabled_alerts_are_rejected_without_running_the_service(): void
    {
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner, ['alerts_enabled' => false]);
        $this->loginAs($owner);

        $service = Mockery::mock(SavedSearchAlertService::class);
        $service->shouldNotReceive('processSearch');
        $this->app->instance(SavedSearchAlertService::class, $service);

        $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonPath('message', 'Enable alerts before checking this saved search.');

        $this->assertSame(0, Notification::count());
    }

    public function test_service_failure_is_handled_safely_without_leaking_details(): void
    {
        $owner = User::factory()->create();
        $search = $this->makeSavedSearch($owner);
        $this->loginAs($owner);

        $service = Mockery::mock(SavedSearchAlertService::class);
        $service->shouldReceive('processSearch')
            ->once()
            ->andThrow(new RuntimeException('synthetic failure with internal detail'));
        $this->app->instance(SavedSearchAlertService::class, $service);

        $response = $this->postJson("/api/v1/saved-searches/{$search->id}/check", [], self::SPA_HEADERS)
            ->assertStatus(500)
            ->assertJsonPath('message', 'The saved-search alert check could not be completed.');

        $this->assertStringNotContainsString('synthetic failure', $response->getContent());
        $this->assertSame(0, Notification::count());
    }
}
