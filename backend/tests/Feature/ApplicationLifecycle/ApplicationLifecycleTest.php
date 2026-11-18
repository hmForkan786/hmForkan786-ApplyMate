<?php

namespace Tests\Feature\ApplicationLifecycle;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class ApplicationLifecycleTest extends TestCase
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

    private function makeApplication(\App\Models\User $user): \App\Models\Application
    {
        $job = \App\Models\JobListing::create([
            'company_name' => 'ACME',
            'title' => 'Backend Engineer',
            'description' => 'Build APIs.',
        ]);

        return $user->applications()->create([
            'job_listing_id' => $job->id,
            'status' => 'applied',
            'applied_date' => now()->toDateString(),
        ]);
    }

    private function cannedInterview(): string
    {
        return json_encode([
            'behavioral' => ['Tell me about yourself.'],
            'technical' => ['Explain REST.'],
            'questions' => [['question' => 'Why us?', 'category' => 'behavioral', 'suggested_answer' => 'Because...']],
            'missing_info' => ['Portfolio'],
        ]);
    }

    private function cannedFollowUp(): string
    {
        return json_encode([
            'subject' => 'Following up',
            'body' => 'Hello, checking in.',
        ]);
    }

    public function test_interview_prep_requires_auth(): void
    {
        $this->postJson('/api/v1/applications/999/interview-preparation', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_generate_interview_prep(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: $this->cannedInterview(),
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $resp = $this->postJson("/api/v1/applications/{$app->id}/interview-preparation", [], self::SPA_HEADERS);
        $resp->assertStatus(201);
        $this->assertNotEmpty($resp->json('preparation.content.questions'));

        $this->getJson("/api/v1/applications/{$app->id}/interview-preparation", self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_cross_user_cannot_access_interview_prep(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();
        $app = $this->makeApplication($userA);

        $this->actingAs($userB);
        $this->postJson("/api/v1/applications/{$app->id}/interview-preparation", [], self::SPA_HEADERS)->assertStatus(403);
        $this->getJson("/api/v1/applications/{$app->id}/interview-preparation", self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_follow_up_draft(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: $this->cannedFollowUp(),
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $resp = $this->postJson("/api/v1/applications/{$app->id}/follow-up", [], self::SPA_HEADERS);
        $resp->assertStatus(201);
        $this->assertSame('Following up', $resp->json('draft.subject'));

        $this->patchJson("/api/v1/applications/{$app->id}/follow-up", [
            'body' => 'Edited body',
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('draft.body', 'Edited body');
    }

    public function test_follow_up_requires_auth(): void
    {
        $this->postJson('/api/v1/applications/999/follow-up', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_invalid_interview_prep_output_returns_422(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: 'not json',
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $this->postJson("/api/v1/applications/{$app->id}/interview-preparation", [], self::SPA_HEADERS)
            ->assertStatus(422);
    }

    public function test_lifecycle_fields_update(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $this->putJson("/api/v1/applications/{$app->id}", [
            'follow_up_date' => '2026-12-01',
            'reminder_at' => '2026-11-20 10:00:00',
            'interview_notes' => 'Bring portfolio.',
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('application.follow_up_date', '2026-12-01')
            ->assertJsonPath('application.interview_notes', 'Bring portfolio.');

        $actions = $this->getJson('/api/v1/applications/actions', self::SPA_HEADERS);
        $actions->assertStatus(200);
    }
}
