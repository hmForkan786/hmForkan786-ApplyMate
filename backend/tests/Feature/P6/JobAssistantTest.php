<?php

namespace Tests\Feature\P6;

use App\Models\AiSetting;
use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use App\Services\AiConsentService;
use App\Services\CareerProfileService;
use App\Services\JobAnalysisService;
use App\Services\JobDeduplicationService;
use App\Services\JobImport\JobNormalizationService;
use App\Services\JobProfileAssessmentService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class JobAssistantTest extends TestCase
{
    use RefreshDatabase;

    private function job(array $overrides = []): JobListing
    {
        $source = JobSource::create(['name' => 'Fixture', 'type' => 'json']);

        return JobListing::create(array_merge([
            'job_source_id' => $source->id,
            'company_name' => 'Fixture Co',
            'title' => 'Laravel Developer',
            'location' => 'Remote',
            'country' => 'US',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'description' => 'Build and maintain Laravel applications with Vue.',
            'requirements' => 'Laravel, Vue, PHP',
            'required_skills' => ['laravel', 'vue'],
            'preferred_skills' => ['php'],
            'sponsorship_status' => 'supported',
            'salary_min' => 90000,
            'salary_max' => 120000,
            'salary_currency' => 'USD',
        ], $overrides));
    }

    public function test_profile_extended_fields_and_completeness(): void
    {
        $user = User::factory()->create();
        $this->actingAs($user)->putJson('/api/v1/profile/', [
            'name' => 'Test User',
            'headline' => 'Backend Engineer',
            'summary' => 'Verified summary',
            'location' => 'Remote',
            'skills' => ['laravel', 'vue'],
            'preferred_locations' => ['Remote', 'US'],
            'work_authorization' => ['needs_sponsorship' => false],
            'dealbreakers' => ['night shift'],
        ])->assertStatus(200);

        $this->actingAs($user)->postJson('/api/v1/profile/certifications', ['name' => 'AWS Certified'])->assertStatus(201);
        $this->actingAs($user)->postJson('/api/v1/profile/projects', ['title' => 'Open Source Tool'])->assertStatus(201);
        $this->actingAs($user)->postJson('/api/v1/profile/languages', ['name' => 'English', 'proficiency' => 'native'])->assertStatus(201);

        $response = $this->actingAs($user)->getJson('/api/v1/profile/');
        $response->assertStatus(200)
            ->assertJsonPath('profile.headline', 'Backend Engineer')
            ->assertJsonCount(1, 'certifications')
            ->assertJsonCount(1, 'projects')
            ->assertJsonCount(1, 'languages');
        $this->assertGreaterThan(0, $response->json('completeness.percent'));
        $this->assertSame(1, app(CareerProfileService::class)->completeness($user)['counts']['skills'] > 0 ? 1 : 0);
    }

    public function test_normalization_and_deduplication(): void
    {
        $service = app(JobNormalizationService::class);
        $normalized = $service->normalize([
            'title' => 'Laravel Developer',
            'company' => 'Fixture Co',
            'location' => 'Remote',
            'work_mode' => 'remote',
            'description' => 'Build Laravel applications',
            'required_skills' => 'laravel, php',
        ]);
        $this->assertSame('remote', $normalized['remote_type']);
        $this->assertSame(['laravel', 'php'], $normalized['required_skills']);

        $job = $this->job();
        $hash = app(JobDeduplicationService::class)->contentHash($normalized);
        $this->assertMatchesRegularExpression('/^[a-f0-9]{64}$/', $hash);

        $duplicate = $this->job(['company_name' => 'Fixture Co', 'title' => 'Laravel Developer',
            'location' => 'Remote', 'description' => 'Build and maintain Laravel applications with Vue.']);
        $result = app(JobDeduplicationService::class)->classify([
            'company_name' => 'Fixture Co', 'title' => 'Laravel Developer',
            'location' => 'Remote', 'description' => 'Build and maintain Laravel applications with Vue.',
        ], $duplicate);
        $this->assertSame('duplicate', $result['status']);
        $this->assertSame($job->id, $result['duplicate_of_id']);
    }

    public function test_ai_consent_gate_blocks_before_analysis(): void
    {
        $user = User::factory()->create();
        $job = $this->job();
        $service = app(JobAnalysisService::class);

        try {
            $service->analyze($user, $job);
            $this->fail('Expected consent gate.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('consent', $e->getMessage());
        }

        app(AiConsentService::class)->grant($user, 'openrouter', ['job_analysis']);
        $this->assertTrue(app(AiConsentService::class)->state($user)['enabled']);
    }

    public function test_structured_analysis_and_profile_assessment(): void
    {
        $user = User::factory()->create();
        $job = $this->job();
        $user->profile()->create(['skills' => ['laravel', 'vue', 'php'], 'location' => 'Remote']);

        AiSetting::current()->update([
            'active_provider' => 'openrouter',
            'active_model' => 'test-model',
            'api_keys' => ['openrouter' => 'synthetic-key'],
        ]);
        app(AiConsentService::class)->grant($user, 'openrouter', ['job_analysis']);

        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response([
                'id' => 'gen-p6',
                'choices' => [[
                    'message' => ['content' => json_encode([
                        'must_have_skills' => ['laravel', 'vue'],
                        'nice_to_have_skills' => ['php'],
                        'seniority' => 'mid',
                        'location_constraints' => ['remote'],
                        'visa_constraints' => [],
                        'red_flags' => [],
                        'summary' => 'Backend role',
                    ])],
                    'finish_reason' => 'stop',
                ]],
                'model' => 'test-model',
                'usage' => ['prompt_tokens' => 10, 'completion_tokens' => 20, 'total_tokens' => 30],
            ], 200),
        ]);

        $analysis = app(JobAnalysisService::class)->analyze($user, $job);
        $this->assertFalse($analysis['cached']);
        $this->assertSame(['laravel', 'vue'], $analysis['analysis']['must_have_skills']);

        $assessment = app(JobProfileAssessmentService::class)->assess($user, $job, array_merge(
            $analysis['analysis'], ['provider' => $analysis['provider']]
        ));
        $this->assertGreaterThanOrEqual(0, $assessment['score']);
        $this->assertLessThanOrEqual(100, $assessment['score']);
        $this->assertContains($assessment['recommendation'], ['Strong Match', 'Partial Match', 'Ineligible / Low Match']);
        $this->assertDatabaseHas('job_profile_assessments', ['user_id' => $user->id, 'job_listing_id' => $job->id]);
    }
}
