<?php

namespace Tests\Feature\ResumeAnalysis;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use Tests\TestCase;

class ResumeAnalysisTest extends TestCase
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

    private function cannedJson(): string
    {
        return json_encode([
            'summary' => 'Experienced PHP developer.',
            'strengths' => ['Backend', 'APIs'],
            'skills' => ['PHP', 'Laravel'],
            'job_titles' => ['Backend Engineer'],
            'education' => [['institution' => 'Uni', 'degree' => 'BSc', 'field' => 'CS', 'year' => '2019']],
            'experience' => [['company' => 'ACME', 'title' => 'Engineer', 'start' => '2020', 'end' => '2023', 'description' => 'Built APIs']],
            'achievements' => ['Shipped v1'],
            'keywords' => ['php', 'api'],
            'missing_info' => ['Phone missing'],
            'improvements' => ['Add metrics'],
        ]);
    }

    private function makeAnalysis(\App\Models\User $user, \App\Models\Resume $resume): \App\Models\ResumeAnalysis
    {
        return \App\Models\ResumeAnalysis::create([
            'user_id' => $user->id,
            'resume_id' => $resume->id,
            'status' => 'completed',
            'extracted' => json_decode($this->cannedJson(), true),
            'profile_gaps' => ['Phone number is missing from your profile.'],
            'suggestions' => [['type' => 'skill', 'value' => 'PHP']],
        ]);
    }

    private function mockService(\App\Models\ResumeAnalysis $analysis): void
    {
        $this->mock(\App\Services\ResumeAnalysisService::class, function ($mock) use ($analysis) {
            $mock->shouldReceive('analyze')->andReturn($analysis);
        });
    }

    public function test_analyze_requires_auth(): void
    {
        $this->postJson('/api/v1/profile/resume-analysis/analyze', ['resume_id' => 1], self::SPA_HEADERS)
            ->assertStatus(401);
    }

    public function test_analyze_owned_resume(): void
    {
        Storage::fake('local');
        $user = $this->registerAndLogin();

        $file = UploadedFile::fake()->create('cv.pdf', 10, 'application/pdf');
        $upload = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));
        $upload->assertStatus(201);
        $resumeId = $upload->json('resume.id');
        $resume = \App\Models\Resume::find($resumeId);

        $analysis = $this->makeAnalysis($user, $resume);
        $this->mockService($analysis);

        $resp = $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS);

        $resp->assertStatus(201);
        $this->assertSame('Experienced PHP developer.', $resp->json('analysis.extracted.summary'));
        $this->assertContains('PHP', $resp->json('analysis.extracted.skills'));
        $this->assertNotEmpty($resp->json('analysis.suggestions'));
    }

    public function test_analyze_malformed_resume_returns_422(): void
    {
        Storage::fake('local');
        $user = $this->registerAndLogin();

        // Fake PDF passes upload validation but is not a real PDF.
        $file = UploadedFile::fake()->create('cv.pdf', 10, 'application/pdf');
        $upload = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));
        $upload->assertStatus(201);
        $resumeId = $upload->json('resume.id');

        $resp = $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS);

        $resp->assertStatus(422);
    }

    public function test_analyze_non_owned_resume_returns_403(): void
    {
        Storage::fake('local');
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        $resume = $userA->resumes()->create([
            'original_name' => 'x.pdf',
            'stored_path' => 'resumes/x.pdf',
            'mime_type' => 'application/pdf',
            'size' => 10,
        ]);

        $this->actingAs($userB);
        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resume->id,
        ], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_latest_and_history(): void
    {
        Storage::fake('local');
        $user = $this->registerAndLogin();

        $file = UploadedFile::fake()->create('cv.pdf', 10, 'application/pdf');
        $upload = $this->post('/api/v1/profile/resumes', ['file' => $file], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));
        $upload->assertStatus(201);
        $resumeId = $upload->json('resume.id');
        $resume = \App\Models\Resume::find($resumeId);

        $analysis = $this->makeAnalysis($user, $resume);
        $this->mockService($analysis);

        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        $this->getJson('/api/v1/profile/resume-analysis/latest', self::SPA_HEADERS)
            ->assertStatus(200);
        $this->getJson('/api/v1/profile/resume-analysis/history', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'analyses');
    }

    public function test_apply_suggestions(): void
    {
        $user = $this->registerAndLogin();

        $this->postJson('/api/v1/profile/resume-analysis/apply-suggestions', [
            'suggestions' => [
                ['type' => 'skill', 'value' => 'PHP'],
                ['type' => 'skill', 'value' => 'Laravel'],
                ['type' => 'summary', 'value' => 'New summary'],
            ],
        ], self::SPA_HEADERS)->assertStatus(200);

        $profile = $this->getJson('/api/v1/profile', self::SPA_HEADERS);
        $this->assertContains('PHP', $profile->json('skills'));
        $this->assertContains('Laravel', $profile->json('skills'));
        $this->assertSame('New summary', $profile->json('profile.summary'));
    }

    public function test_apply_suggestions_requires_auth(): void
    {
        $this->postJson('/api/v1/profile/resume-analysis/apply-suggestions', [
            'suggestions' => [],
        ], self::SPA_HEADERS)->assertStatus(401);
    }
}
