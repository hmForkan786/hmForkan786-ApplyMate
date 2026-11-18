<?php

namespace Tests\Feature\ApplicationPreparation;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class ApplicationPreparationTest extends TestCase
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
            'status' => 'draft',
        ]);
    }

    private function cannedPrep(): string
    {
        return json_encode([
            'summary' => 'Tailored summary.',
            'skills_to_highlight' => ['PHP'],
            'experience_bullets' => ['Built APIs'],
            'cover_letter' => 'Dear hiring manager...',
            'screening_answers' => [['question' => 'Why?', 'answer' => 'Because.']],
            'notes' => 'Draft',
            'missing_info' => ['Portfolio'],
        ]);
    }

    public function test_prepare_requires_auth(): void
    {
        $this->postJson('/api/v1/applications/999/preparation', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_prepare_owned_application(): void
    {
        $user = $this->registerAndLogin();
        $application = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: $this->cannedPrep(),
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $resp = $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS);
        $resp->assertStatus(201);
        $this->assertSame('Tailored summary.', $resp->json('preparation.content.summary'));

        $this->getJson("/api/v1/applications/{$application->id}/preparation", self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_cross_user_cannot_prepare(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();
        $application = $this->makeApplication($userA);

        $this->actingAs($userB);
        $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS)
            ->assertStatus(403);
        $this->getJson("/api/v1/applications/{$application->id}/preparation", self::SPA_HEADERS)
            ->assertStatus(403);
    }

    public function test_regenerate_and_update(): void
    {
        $user = $this->registerAndLogin();
        $application = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: $this->cannedPrep(),
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS)->assertStatus(201);

        $this->postJson("/api/v1/applications/{$application->id}/preparation/regenerate", [], self::SPA_HEADERS)
            ->assertStatus(200);

        $this->patchJson("/api/v1/applications/{$application->id}/preparation", [
            'notes' => 'My notes',
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('preparation.notes', 'My notes');
    }

    public function test_invalid_ai_output_returns_422(): void
    {
        $user = $this->registerAndLogin();
        $application = $this->makeApplication($user);

        $mockResponse = new \App\Services\Ai\DTOs\AiResponse(
            content: 'not json',
            provider: 'mock',
            model: 'mock-model',
            usage: new \App\Services\Ai\DTOs\AiUsage(10, 5, 15),
        );
        $this->mock(\App\Services\Ai\AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $this->postJson("/api/v1/applications/{$application->id}/preparation", [], self::SPA_HEADERS)
            ->assertStatus(422);
    }
}
