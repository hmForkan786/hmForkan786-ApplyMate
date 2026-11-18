<?php

namespace Tests\Feature\Applications;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class ApplicationTest extends TestCase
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

    private function makeJob(array $overrides = []): \App\Models\JobListing
    {
        return \App\Models\JobListing::create(array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build things.',
        ], $overrides));
    }

    public function test_applications_require_authentication(): void
    {
        $this->getJson('/api/v1/applications', self::SPA_HEADERS)->assertStatus(401);
        $this->postJson('/api/v1/applications', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_application_crud(): void
    {
        $user = $this->registerAndLogin();
        $job = $this->makeJob();

        $create = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
            'cover_letter' => 'Hello',
            'notes' => 'First note',
            'source' => 'manual',
        ], self::SPA_HEADERS);

        $create->assertStatus(201);
        $id = $create->json('application.id');

        $this->getJson("/api/v1/applications/{$id}", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('application.cover_letter', 'Hello');

        $this->putJson("/api/v1/applications/{$id}", [
            'notes' => 'Updated note',
        ], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('application.notes', 'Updated note');

        $this->deleteJson("/api/v1/applications/{$id}", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->getJson("/api/v1/applications/{$id}", self::SPA_HEADERS)
            ->assertStatus(404);
    }

    public function test_application_validation_requires_job(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/applications', [], self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors(['job_listing_id']);
    }

    public function test_duplicate_application_returns_409(): void
    {
        $this->registerAndLogin();
        $job = $this->makeJob();

        $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ], self::SPA_HEADERS)->assertStatus(201);

        $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ], self::SPA_HEADERS)->assertStatus(409);
    }

    public function test_status_update_and_history(): void
    {
        $this->registerAndLogin();
        $job = $this->makeJob();

        $create = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ], self::SPA_HEADERS);
        $id = $create->json('application.id');

        $this->patchJson("/api/v1/applications/{$id}/status", [
            'status' => 'applied',
            'notes' => 'Submitted',
        ], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('application.status', 'applied')
            ->assertJsonPath('application.applied_date', now()->toDateString());

        $detail = $this->getJson("/api/v1/applications/{$id}", self::SPA_HEADERS);
        $detail->assertStatus(200);
        $this->assertCount(2, $detail->json('application.status_histories'));
        $this->assertSame('applied', $detail->json('application.status_histories.0.to_status'));
    }

    public function test_invalid_status_rejected(): void
    {
        $this->registerAndLogin();
        $job = $this->makeJob();

        $id = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
        ], self::SPA_HEADERS)->json('application.id');

        $this->patchJson("/api/v1/applications/{$id}/status", [
            'status' => 'bogus',
        ], self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_resume_ownership_on_create(): void
    {
        $user = $this->registerAndLogin();
        $job = $this->makeJob();

        $other = \App\Models\User::factory()->create();
        $foreignResume = $other->resumes()->create([
            'original_name' => 'x.pdf',
            'stored_path' => 'resumes/x.pdf',
            'mime_type' => 'application/pdf',
            'size' => 10,
        ]);

        $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
            'resume_id' => $foreignResume->id,
        ], self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_filtering_by_status(): void
    {
        $this->registerAndLogin();
        $job1 = $this->makeJob(['title' => 'Job One']);
        $job2 = $this->makeJob(['title' => 'Job Two']);

        $a1 = $this->postJson('/api/v1/applications', ['job_listing_id' => $job1->id], self::SPA_HEADERS)->json('application.id');
        $this->postJson('/api/v1/applications', ['job_listing_id' => $job2->id], self::SPA_HEADERS);

        $this->patchJson("/api/v1/applications/{$a1}/status", ['status' => 'applied'], self::SPA_HEADERS);

        $resp = $this->getJson('/api/v1/applications?status=applied', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertCount(1, $resp->json('data'));
    }

    public function test_cross_user_cannot_access_application(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();
        $job = $this->makeJob();

        $app = $userA->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);

        $this->actingAs($userB);

        $this->getJson("/api/v1/applications/{$app->id}", self::SPA_HEADERS)->assertStatus(403);
        $this->putJson("/api/v1/applications/{$app->id}", ['notes' => 'x'], self::SPA_HEADERS)->assertStatus(403);
        $this->deleteJson("/api/v1/applications/{$app->id}", [], self::SPA_HEADERS)->assertStatus(403);
        $this->patchJson("/api/v1/applications/{$app->id}/status", ['status' => 'applied'], self::SPA_HEADERS)->assertStatus(403);
    }
}
