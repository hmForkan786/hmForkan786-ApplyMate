<?php

namespace Tests\Feature\Jobs;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\SavedJob;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\DB;
use Tests\TestCase;

/**
 * API contract consumed by the dedicated Saved Jobs page.
 *
 * The endpoint already existed; this test pins the shape, newest-first order,
 * source relation and owner isolation that the user-facing page relies on.
 * No application, e-mail or external submission is involved.
 */
class SavedJobsPageContractTest extends TestCase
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

    private function makeJob(JobSource $source, string $title): JobListing
    {
        return JobListing::create([
            'job_source_id' => $source->id,
            'company_name' => 'Synthetic Corp',
            'title' => $title,
            'description' => 'Synthetic role used only for saved-job contract testing.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'sponsorship_status' => 'unknown',
        ]);
    }

    public function test_saved_jobs_feed_is_newest_first_source_aware_and_owner_scoped(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $this->loginAs($owner);

        $source = JobSource::create([
            'name' => 'Synthetic Board',
            'type' => 'json_api',
            'base_url' => 'https://boards.example.invalid',
        ]);
        $older = $this->makeJob($source, 'Senior PHP Engineer');
        $newer = $this->makeJob($source, 'Remote PHP Platform Engineer');
        $otherJob = $this->makeJob($source, 'Data Scientist');

        $this->postJson("/api/v1/jobs/{$older->id}/save", [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved', true);
        $this->postJson("/api/v1/jobs/{$newer->id}/save", [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved', true);

        // Make the newest-first assertion deterministic even when both writes
        // happen inside the same second.
        DB::table('saved_jobs')->where('job_listing_id', $older->id)
            ->update(['created_at' => now()->subMinutes(5)]);
        DB::table('saved_jobs')->where('job_listing_id', $newer->id)
            ->update(['created_at' => now()->subMinute()]);

        $response = $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(2, 'jobs');
        $this->assertSame(
            [$newer->id, $older->id],
            array_column($response->json('jobs'), 'id')
        );
        $this->assertSame('Synthetic Board', $response->json('jobs.0.source.name'));
        $this->assertSame('Remote PHP Platform Engineer', $response->json('jobs.0.title'));
        $this->assertSame('remote', $response->json('jobs.0.remote_type'));

        // A different user's bookmarks must not appear in this feed.
        $this->app['auth']->forgetGuards();
        $this->flushSession();
        $this->actingAs($other, 'web');
        $this->postJson("/api/v1/jobs/{$otherJob->id}/save", [], self::SPA_HEADERS)->assertStatus(200);
        $otherResponse = $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'jobs');
        $this->assertSame([$otherJob->id], array_column($otherResponse->json('jobs'), 'id'));

        // Owner removal only affects the owner's bookmark.
        $this->app['auth']->forgetGuards();
        $this->flushSession();
        $this->actingAs($owner, 'web');
        $this->deleteJson("/api/v1/jobs/{$newer->id}/save", [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved', false);

        $afterRemoval = $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'jobs');
        $this->assertSame([$older->id], array_column($afterRemoval->json('jobs'), 'id'));
        $this->assertSame(0, SavedJob::where('user_id', $other->id)
            ->where('job_listing_id', $newer->id)
            ->count());
    }
}
