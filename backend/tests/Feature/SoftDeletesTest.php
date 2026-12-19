<?php

namespace Tests\Feature;

use App\Models\Application;
use App\Models\JobListing;
use App\Models\User;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Schema;
use Tests\TestCase;

/**
 * Step 3: soft deletes on job_listings and applications.
 * Covers delete -> listing exclusion -> restore, the unique
 * (user_id, job_listing_id) constraint against trashed rows, saved-jobs
 * null filtering, and migration rollback/reapply.
 */
class SoftDeletesTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private const MIGRATION_PATH = 'database/migrations/2026_12_11_100001_add_soft_deletes_to_jobs_and_applications.php';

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
            'posted_at' => Carbon::now()->subDays(2),
        ], $overrides));
    }

    /** @return array<int, int> ids projected from a paginator data[] payload */
    private function listedIds(string $url): array
    {
        $response = $this->getJson($url)->assertOk();

        return collect($response->json('data'))->pluck('id')->all();
    }

    public function test_job_delete_soft_deletes_and_restore_makes_it_visible_again(): void
    {
        $user = User::factory()->create(['is_admin' => true]);
        $job = $this->makeJob();
        $this->loginAs($user);

        $this->assertContains($job->id, $this->listedIds('/api/v1/jobs'));

        $this->deleteJson("/api/v1/jobs/{$job->id}")->assertOk()
            ->assertJson(['message' => 'Job deleted.']);

        $this->assertSoftDeleted('job_listings', ['id' => $job->id]);
        $this->assertNotContains($job->id, $this->listedIds('/api/v1/jobs'));
        $this->getJson("/api/v1/jobs/{$job->id}")->assertNotFound();

        $job->restore();

        $this->assertContains($job->id, $this->listedIds('/api/v1/jobs'));
        $this->getJson("/api/v1/jobs/{$job->id}")->assertOk();
    }

    public function test_application_delete_soft_deletes_and_listing_excludes_it(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob();
        $this->loginAs($user);

        $created = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ])->assertStatus(201);

        $applicationId = $created->json('application.id');
        $this->assertContains($applicationId, $this->listedIds('/api/v1/applications'));

        $this->deleteJson("/api/v1/applications/{$applicationId}")->assertOk()
            ->assertJson(['message' => 'Application deleted.']);

        $this->assertSoftDeleted('applications', ['id' => $applicationId]);
        $this->assertNotContains($applicationId, $this->listedIds('/api/v1/applications'));

        Application::withTrashed()->findOrFail($applicationId)->restore();

        $this->assertContains($applicationId, $this->listedIds('/api/v1/applications'));
    }

    public function test_reapplying_after_delete_restores_instead_of_duplicating(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob();
        $this->loginAs($user);

        $created = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
            'status' => 'applied',
        ])->assertStatus(201);
        $applicationId = $created->json('application.id');

        $this->deleteJson("/api/v1/applications/{$applicationId}")->assertOk();

        // Re-applying must restore the trashed row (unique key), not 409/500.
        $response = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ])->assertStatus(201);

        $this->assertSame($applicationId, $response->json('application.id'));
        $this->assertSame(1, Application::withTrashed()
            ->where('user_id', $user->id)
            ->where('job_listing_id', $job->id)
            ->count());
        $this->assertFalse(Application::findOrFail($applicationId)->trashed());
    }

    public function test_saved_jobs_excludes_soft_deleted_jobs_without_nulls(): void
    {
        $user = User::factory()->create(['is_admin' => true]);
        $job = $this->makeJob();
        $this->loginAs($user);

        $this->postJson("/api/v1/jobs/{$job->id}/save")->assertOk();

        $saved = $this->getJson('/api/v1/jobs/saved')->assertOk();
        $this->assertSame([$job->id], collect($saved->json('jobs'))->pluck('id')->all());

        $this->deleteJson("/api/v1/jobs/{$job->id}")->assertOk();

        $saved = $this->getJson('/api/v1/jobs/saved')->assertOk();
        $this->assertSame([], $saved->json('jobs'));
    }

    public function test_soft_delete_migration_rolls_back_and_reapplies(): void
    {
        $this->assertTrue(Schema::hasColumn('job_listings', 'deleted_at'));
        $this->assertTrue(Schema::hasColumn('applications', 'deleted_at'));

        Artisan::call('migrate:rollback', [
            '--path' => self::MIGRATION_PATH,
            '--force' => true,
        ]);

        $this->assertFalse(Schema::hasColumn('job_listings', 'deleted_at'));
        $this->assertFalse(Schema::hasColumn('applications', 'deleted_at'));

        Artisan::call('migrate', [
            '--path' => self::MIGRATION_PATH,
            '--force' => true,
        ]);

        $this->assertTrue(Schema::hasColumn('job_listings', 'deleted_at'));
        $this->assertTrue(Schema::hasColumn('applications', 'deleted_at'));
    }
}
