<?php

namespace Tests\Feature\Documents;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class DocumentExportTest extends TestCase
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

    public function test_export_requires_auth(): void
    {
        $this->getJson('/api/v1/applications/999/export/cover-letter/pdf', array_merge(self::SPA_HEADERS, [
            'Accept' => 'application/json',
        ]))->assertStatus(401);
    }

    public function test_cross_user_cannot_export(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();
        $app = $this->makeApplication($userA);

        $this->actingAs($userB);
        $this->get("/api/v1/applications/{$app->id}/export/cover-letter/pdf", self::SPA_HEADERS)->assertStatus(403);
        $this->get("/api/v1/applications/{$app->id}/export/resume/docx", self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_cover_letter_pdf(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        \App\Models\ApplicationPreparation::create([
            'user_id' => $user->id,
            'application_id' => $app->id,
            'content' => ['cover_letter' => 'Dear hiring manager, hello.'],
        ]);

        $resp = $this->get("/api/v1/applications/{$app->id}/export/cover-letter/pdf", self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertStringStartsWith('%PDF', $resp->getContent());
    }

    public function test_cover_letter_docx(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        \App\Models\ApplicationPreparation::create([
            'user_id' => $user->id,
            'application_id' => $app->id,
            'content' => ['cover_letter' => 'Dear hiring manager, hello.'],
        ]);

        $resp = $this->get("/api/v1/applications/{$app->id}/export/cover-letter/docx", self::SPA_HEADERS);
        $resp->assertStatus(200);
        // DOCX is a zip
        $this->assertStringStartsWith('PK', $resp->getContent());
    }

    public function test_resume_docx(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        \App\Models\ApplicationPreparation::create([
            'user_id' => $user->id,
            'application_id' => $app->id,
            'content' => ['summary' => 'Summary.', 'skills_to_highlight' => ['PHP']],
        ]);

        $resp = $this->get("/api/v1/applications/{$app->id}/export/resume/docx", self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertStringStartsWith('PK', $resp->getContent());
    }

    public function test_resume_pdf(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $resp = $this->get("/api/v1/applications/{$app->id}/export/resume/pdf", self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertStringStartsWith('%PDF', $resp->getContent());
    }

    public function test_export_empty_content_still_generates(): void
    {
        $user = $this->registerAndLogin();
        $app = $this->makeApplication($user);

        $resp = $this->get("/api/v1/applications/{$app->id}/export/cover-letter/pdf", self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertStringStartsWith('%PDF', $resp->getContent());
    }
}
