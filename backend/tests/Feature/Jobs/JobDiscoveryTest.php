<?php

namespace Tests\Feature\Jobs;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.4: advanced job search/discovery filters, sorting, pagination and validation.
 * Uses no paid AI calls and no external network access.
 */
class JobDiscoveryTest extends TestCase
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
            'description' => 'Build reliable PHP APIs and services.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'salary_min' => 60000,
            'salary_max' => 90000,
            'salary_currency' => 'EUR',
            'sponsorship_status' => 'supported',
            'posted_at' => Carbon::now()->subDays(2),
        ], $overrides));
    }

    public function test_combined_filters_are_authoritative(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $sourceA = JobSource::create(['name' => 'Board A', 'type' => 'manual']);
        $sourceB = JobSource::create(['name' => 'Board B', 'type' => 'manual']);

        $match = $this->makeJob([
            'company_name' => 'Globex',
            'title' => 'Senior PHP Engineer',
            'location' => 'Hamburg',
            'country' => 'DE',
            'remote_type' => 'hybrid',
            'employment_type' => 'contract',
            'sponsorship_status' => 'supported',
            'job_source_id' => $sourceA->id,
            'salary_min' => 70000,
            'salary_max' => 100000,
            'posted_at' => Carbon::now()->subDays(3),
        ]);
        $this->makeJob(['company_name' => 'Initech', 'job_source_id' => $sourceB->id, 'remote_type' => 'on_site']);
        $this->makeJob(['company_name' => 'Globex', 'remote_type' => 'remote', 'employment_type' => 'full-time']);

        $resp = $this->getJson('/api/v1/jobs?company=Globex&location=Hamburg&country=DE&remote_type=hybrid&employment_type=contract&sponsorship_status=supported&job_source_id='.$sourceA->id.'&salary_min=60000&salary_max=120000&published_within_days=30', self::SPA_HEADERS);

        $resp->assertStatus(200);
        $this->assertSame(1, $resp->json('total'));
        $this->assertSame($match->id, $resp->json('data.0.id'));
    }

    public function test_salary_range_overlap_and_validation(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $inside = $this->makeJob(['title' => 'Inside', 'salary_min' => 50000, 'salary_max' => 80000]);
        $this->makeJob(['title' => 'Below', 'salary_min' => 20000, 'salary_max' => 40000]);
        $this->makeJob(['title' => 'Unknown upper', 'salary_min' => 70000, 'salary_max' => null]);

        $resp = $this->getJson('/api/v1/jobs?salary_min=45000&salary_max=85000', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $ids = collect($resp->json('data'))->pluck('id')->all();
        $this->assertContains($inside->id, $ids);
        $this->assertNotContains(JobListing::where('title', 'Below')->value('id'), $ids);
        $this->assertContains(JobListing::where('title', 'Unknown upper')->value('id'), $ids);

        $this->getJson('/api/v1/jobs?salary_min=90000&salary_max=50000', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors(['salary_min']);
    }

    public function test_recency_filter_and_invalid_values(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $recent = $this->makeJob(['title' => 'Recent', 'posted_at' => Carbon::now()->subDays(2)]);
        $this->makeJob(['title' => 'Old', 'posted_at' => Carbon::now()->subDays(40)]);

        $resp = $this->getJson('/api/v1/jobs?published_within_days=7', self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame([$recent->id], collect($resp->json('data'))->pluck('id')->all());

        $this->getJson('/api/v1/jobs?published_within_days=0', self::SPA_HEADERS)->assertStatus(422);
        $this->getJson('/api/v1/jobs?sort=unknown', self::SPA_HEADERS)->assertStatus(422);
        $this->getJson('/api/v1/jobs?remote_type=space', self::SPA_HEADERS)->assertStatus(422);
        $this->getJson('/api/v1/jobs?min_match_score=101', self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_pagination_occurs_after_authoritative_filtering(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        for ($i = 1; $i <= 5; $i++) {
            $this->makeJob(['title' => "Remote {$i}", 'remote_type' => 'remote']);
        }
        $this->makeJob(['title' => 'Onsite', 'remote_type' => 'on_site']);

        $resp = $this->getJson('/api/v1/jobs?remote_type=remote&per_page=2&page=2&sort=newest', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('per_page', 2)
            ->assertJsonPath('current_page', 2)
            ->assertJsonPath('total', 5)
            ->assertJsonPath('last_page', 3);

        $this->assertCount(2, $resp->json('data'));
        foreach ($resp->json('data') as $row) {
            $this->assertSame('remote', $row['remote_type']);
        }
    }

    public function test_keyword_search_matches_company_and_location_deterministically(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $byCompany = $this->makeJob(['company_name' => 'Globex Labs', 'title' => 'Developer', 'location' => 'Remote']);
        $byLocation = $this->makeJob(['company_name' => 'Other', 'title' => 'Designer', 'location' => 'Globex City']);

        $resp = $this->getJson('/api/v1/jobs?q=globex', self::SPA_HEADERS)->assertStatus(200);
        $ids = collect($resp->json('data'))->pluck('id')->all();
        $this->assertContains($byCompany->id, $ids);
        $this->assertContains($byLocation->id, $ids);
    }

    public function test_sorting_newest_and_salary_reliable(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $old = $this->makeJob(['title' => 'Old', 'posted_at' => Carbon::now()->subDays(10), 'salary_min' => 100000, 'salary_max' => 120000]);
        $new = $this->makeJob(['title' => 'New', 'posted_at' => Carbon::now()->subDay(), 'salary_min' => null, 'salary_max' => null]);

        $newest = $this->getJson('/api/v1/jobs?sort=newest', self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($new->id, $newest->json('data.0.id'));

        $salary = $this->getJson('/api/v1/jobs?sort=salary_reliable', self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($old->id, $salary->json('data.0.id'));
    }

    public function test_min_match_score_filter_and_match_score_sort(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'DE']);

        $high = $this->makeJob([
            'title' => 'PHP Laravel Engineer',
            'company_name' => 'MatchCo',
            'required_skills' => ['PHP', 'Laravel'],
            'requirements' => 'PHP, Laravel.',
            'description' => 'PHP Laravel backend role.',
            'country' => 'DE',
            'remote_type' => 'remote',
        ]);
        $low = $this->makeJob([
            'title' => 'Marketing Manager',
            'company_name' => 'OtherCo',
            'required_skills' => ['Marketing', 'SEO'],
            'requirements' => 'Marketing, SEO.',
            'description' => 'Marketing role.',
            'country' => 'DE',
            'remote_type' => 'remote',
        ]);

        $sorted = $this->getJson('/api/v1/jobs?sort=match_score', self::SPA_HEADERS)->assertStatus(200);
        $sortedIds = collect($sorted->json('data'))->pluck('id')->all();
        $this->assertSame($high->id, $sortedIds[0] ?? null);
        $this->assertContains($low->id, $sortedIds);

        // Use recommended scores to pick a deterministic threshold between the two jobs.
        $rec = $this->getJson('/api/v1/jobs/recommended?sort=match_score&per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $scores = collect($rec->json('data'))->mapWithKeys(fn ($row) => [$row['job']['id'] => (int) $row['match']['score']]);
        $threshold = (int) floor(((int) $scores[$low->id] + (int) $scores[$high->id]) / 2);
        $threshold = max(1, min(100, $threshold));

        $filtered = $this->getJson('/api/v1/jobs?min_match_score='.$threshold.'&sort=match_score', self::SPA_HEADERS)->assertStatus(200);
        $filteredIds = collect($filtered->json('data'))->pluck('id')->all();
        $this->assertNotContains($low->id, $filteredIds);
        $this->assertContains($high->id, $filteredIds);
    }

    public function test_recommended_supports_filters_sorting_and_pagination(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'DE']);

        $recent = $this->makeJob(['title' => 'PHP Developer', 'company_name' => 'Globex', 'remote_type' => 'remote', 'posted_at' => Carbon::now()->subDay(), 'requirements' => 'PHP']);
        $old = $this->makeJob(['title' => 'PHP Engineer', 'company_name' => 'Globex', 'remote_type' => 'remote', 'posted_at' => Carbon::now()->subDays(20), 'requirements' => 'PHP']);
        $this->makeJob(['title' => 'PHP Onsite', 'company_name' => 'Other', 'remote_type' => 'on_site', 'posted_at' => Carbon::now()->subDay(), 'requirements' => 'PHP']);

        $resp = $this->getJson('/api/v1/jobs/recommended?company=Globex&remote_type=remote&published_within_days=30&sort=newest&per_page=1&page=1', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('total', 2)
            ->assertJsonPath('per_page', 1);

        $this->assertCount(1, $resp->json('data'));
        $this->assertSame($recent->id, $resp->json('data.0.job.id'));

        $page2 = $this->getJson('/api/v1/jobs/recommended?company=Globex&remote_type=remote&published_within_days=30&sort=newest&per_page=1&page=2', self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($old->id, $page2->json('data.0.job.id'));
    }

    public function test_saved_jobs_are_user_owned(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $job = $this->makeJob();

        $this->loginAs($owner);
        $this->postJson("/api/v1/jobs/{$job->id}/save", [], self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)->assertStatus(200)->assertJsonCount(1, 'jobs');

        // Validate ownership in isolation for the other user without relying on
        // SPA session guard switching within a single test request flow.
        $this->app['auth']->forgetGuards();
        $this->flushSession();
        $this->actingAs($other, 'web');
        $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)->assertStatus(200)->assertJsonCount(0, 'jobs');
    }

    public function test_existing_discovery_endpoints_remain_functional(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = $this->makeJob();
        $this->getJson('/api/v1/jobs', self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('data.0.id', $job->id);
        $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('job.id', $job->id);
        $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS)->assertStatus(200);
    }
}
