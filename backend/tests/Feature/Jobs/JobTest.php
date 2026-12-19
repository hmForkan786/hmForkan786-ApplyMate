<?php

namespace Tests\Feature\Jobs;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class JobTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function registerAndLogin(): \App\Models\User
    {
        // Job catalogue mutations are administrative; creation still works for
        // ordinary users, but this fixture exercises the full CRUD surface.
        $user = \App\Models\User::factory()->create(['is_admin' => true]);
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);

        return $user;
    }

    private function jobPayload(array $overrides = []): array
    {
        return array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build things.',
            'location' => 'Remote',
            'country' => 'US',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'salary_min' => 80000,
            'salary_max' => 120000,
            'salary_currency' => 'USD',
            'sponsorship_status' => 'supported',
        ], $overrides);
    }

    public function test_jobs_require_authentication(): void
    {
        $this->getJson('/api/v1/jobs', self::SPA_HEADERS)->assertStatus(401);
        $this->postJson('/api/v1/jobs', $this->jobPayload(), self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_job_crud(): void
    {
        $this->registerAndLogin();

        $create = $this->postJson('/api/v1/jobs', $this->jobPayload(), self::SPA_HEADERS);
        $create->assertStatus(201);
        $id = $create->json('job.id');

        $this->getJson("/api/v1/jobs/{$id}", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('job.title', 'Backend Engineer');

        $this->putJson("/api/v1/jobs/{$id}", ['title' => 'Senior Backend Engineer'], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('job.title', 'Senior Backend Engineer');

        $this->deleteJson("/api/v1/jobs/{$id}", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->getJson("/api/v1/jobs/{$id}", self::SPA_HEADERS)
            ->assertStatus(404);
    }

    public function test_job_validation_requires_fields(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/jobs', [], self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors(['company_name', 'title', 'description']);
    }

    public function test_job_filtering_by_keyword_and_remote(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/jobs', $this->jobPayload(['title' => 'Frontend Developer', 'remote_type' => 'on_site']), self::SPA_HEADERS)->assertStatus(201);
        $this->postJson('/api/v1/jobs', $this->jobPayload(['title' => 'Backend Engineer', 'remote_type' => 'remote']), self::SPA_HEADERS)->assertStatus(201);

        $remote = $this->getJson('/api/v1/jobs?remote_type=remote', self::SPA_HEADERS);
        $remote->assertStatus(200);
        $this->assertCount(1, $remote->json('data'));
        $this->assertSame('Backend Engineer', $remote->json('data.0.title'));

        $kw = $this->getJson('/api/v1/jobs?q=Frontend', self::SPA_HEADERS);
        $kw->assertStatus(200);
        $this->assertCount(1, $kw->json('data'));
    }

    public function test_job_filtering_by_sponsorship(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/jobs', $this->jobPayload(['sponsorship_status' => 'supported']), self::SPA_HEADERS)->assertStatus(201);
        $this->postJson('/api/v1/jobs', $this->jobPayload(['title' => 'Other Job', 'sponsorship_status' => 'unavailable']), self::SPA_HEADERS)->assertStatus(201);

        $resp = $this->getJson('/api/v1/jobs?sponsorship_status=supported', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertCount(1, $resp->json('data'));
    }

    public function test_job_pagination(): void
    {
        $this->registerAndLogin();

        for ($i = 0; $i < 5; $i++) {
            $this->postJson('/api/v1/jobs', $this->jobPayload(['title' => "Job {$i}"]), self::SPA_HEADERS)->assertStatus(201);
        }

        $resp = $this->getJson('/api/v1/jobs?per_page=2&page=2', self::SPA_HEADERS);
        $resp->assertStatus(200)
            ->assertJsonPath('per_page', 2)
            ->assertJsonPath('current_page', 2);
        $this->assertCount(2, $resp->json('data'));
    }

    public function test_duplicate_detection_by_source_and_external_id(): void
    {
        $this->registerAndLogin();

        $source = \App\Models\JobSource::create(['name' => 'TestSource', 'type' => 'api']);

        $first = $this->postJson('/api/v1/jobs', $this->jobPayload([
            'job_source_id' => $source->id,
            'external_id' => 'ext-123',
        ]), self::SPA_HEADERS);
        $first->assertStatus(201);

        $second = $this->postJson('/api/v1/jobs', $this->jobPayload([
            'job_source_id' => $source->id,
            'external_id' => 'ext-123',
            'title' => 'Different Title',
        ]), self::SPA_HEADERS);

        $second->assertStatus(200)
            ->assertJsonPath('duplicate', true);
        $this->assertSame($first->json('job.id'), $second->json('job.id'));
    }

    public function test_duplicate_detection_by_url(): void
    {
        $this->registerAndLogin();

        $url = 'https://example.com/jobs/123';

        $first = $this->postJson('/api/v1/jobs', $this->jobPayload(['source_url' => $url]), self::SPA_HEADERS);
        $first->assertStatus(201);

        $second = $this->postJson('/api/v1/jobs', $this->jobPayload([
            'source_url' => $url . '?ref=tracker',
            'title' => 'Duplicate',
        ]), self::SPA_HEADERS);

        $second->assertStatus(200)
            ->assertJsonPath('duplicate', true);
    }

    public function test_saved_jobs_bookmark(): void
    {
        $this->registerAndLogin();

        $create = $this->postJson('/api/v1/jobs', $this->jobPayload(), self::SPA_HEADERS);
        $id = $create->json('job.id');

        $this->postJson("/api/v1/jobs/{$id}/save", [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved', true);

        $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)
            ->assertStatus(200);
        // saved list returns jobs array
        $saved = $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)->json('jobs');
        $this->assertCount(1, $saved);

        $this->deleteJson("/api/v1/jobs/{$id}/save", [], self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('saved', false);

        $savedAfter = $this->getJson('/api/v1/jobs/saved', self::SPA_HEADERS)->json('jobs');
        $this->assertCount(0, $savedAfter);
    }
}
