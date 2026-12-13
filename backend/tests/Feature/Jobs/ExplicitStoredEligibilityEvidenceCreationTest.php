<?php

namespace Tests\Feature\Jobs;

use App\Models\AiSetting;
use App\Models\EligibilityAssessment;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use PhpOffice\PhpWord\IOFactory;
use PhpOffice\PhpWord\PhpWord;
use Tests\TestCase;

/**
 * Focused regression for the explicit UI creation handoff. The SPA may choose
 * only completed analyses from the signed-in user's own resume history, then
 * POST once. Repeated GETs stay read-only; a second explicit POST keeps the
 * backend's existing append/latest-wins policy.
 */
class ExplicitStoredEligibilityEvidenceCreationTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();

        // Legacy credential-free workflow: select the mock adapter explicitly.
        AiSetting::current()->update([
            'active_provider' => 'mock',
            'active_model' => 'mock-model',
            'fallback_provider' => '',
        ]);
    }

    private const CV_TEXT = "Synthetic Evidence Seeker\n"
        ."Email: evidence.seeker@example.invalid\n\n"
        ."Summary: Backend engineer focused on PHP and Laravel APIs.\n"
        ."Skills: PHP, Laravel, Docker\n"
        ."Education: BSc, Synthetic University\n"
        ."Experience: Backend Developer, Synthetic Systems, 2020-2024\n";

    /** @var list<string> */
    private array $tempFiles = [];

    protected function tearDown(): void
    {
        foreach ($this->tempFiles as $path) {
            if (is_file($path)) {
                @unlink($path);
            }
        }

        parent::tearDown();
    }

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeDocx(string $name): UploadedFile
    {
        $path = tempnam(sys_get_temp_dir(), 'applymate-evidence-').'.docx';
        $this->tempFiles[] = $path;

        $word = new PhpWord();
        $section = $word->addSection();
        foreach (explode("\n", self::CV_TEXT) as $line) {
            if ($line !== '') {
                $section->addText($line);
            }
        }
        IOFactory::createWriter($word, 'Word2007')->save($path);

        return new UploadedFile(
            $path,
            $name,
            'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
            null,
            true
        );
    }

    private function uploadCv(string $name = 'analyzed-cv.docx'): int
    {
        $response = $this->post('/api/v1/profile/resumes', [
            'file' => $this->makeDocx($name),
        ], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));

        $response->assertStatus(201);

        return (int) $response->json('resume.id');
    }

    private function createJob(): int
    {
        $response = $this->postJson('/api/v1/jobs', [
            'company_name' => 'Synthetic Evidence Labs',
            'title' => 'Backend PHP Engineer',
            'description' => 'PHP and Laravel APIs. Bachelor degree, 3+ years experience, fluent English.',
            'requirements' => 'PHP, Laravel; Bachelor degree; 3+ years experience; English.',
            'required_skills' => ['PHP', 'Laravel'],
            'preferred_skills' => ['Docker'],
            'country' => 'DE',
            'location' => 'Berlin',
            'remote_type' => 'hybrid',
            'sponsorship_status' => 'unknown',
        ], self::SPA_HEADERS)->assertStatus(201);

        return (int) $response->json('job.id');
    }

    public function test_explicit_creation_uses_only_completed_analysis_from_the_current_user(): void
    {
        Storage::fake('local');
        $user = User::factory()->create();
        $this->loginAs($user);

        $analyzedResumeId = $this->uploadCv('analyzed-cv.docx');
        $unanalyzedResumeId = $this->uploadCv('unanalyzed-cv.docx');
        $jobId = $this->createJob();

        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $analyzedResumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        // The exact data source available to the UI selection control.
        $history = $this->getJson('/api/v1/profile/resume-analysis/history', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'analyses')
            ->assertJsonPath('analyses.0.status', 'completed')
            ->assertJsonPath('analyses.0.resume_id', $analyzedResumeId);
        $analysisId = (int) $history->json('analyses.0.id');

        $resumes = $this->getJson('/api/v1/profile/resumes', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(2, 'resumes');
        $resumeIds = array_column($resumes->json('resumes'), 'id');
        $this->assertContains($analyzedResumeId, $resumeIds);
        $this->assertContains($unanalyzedResumeId, $resumeIds);

        $created = $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $analyzedResumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        $record = $created->json('eligibility_assessment');
        $this->assertSame($user->id, $record['user_id']);
        $this->assertSame($jobId, $record['job_listing_id']);
        $this->assertSame($analyzedResumeId, $record['resume_id']);
        $this->assertSame($analysisId, $record['resume_analysis_id']);
        $this->assertSame('mock', $record['provenance']['generated_by_provider']);
        $this->assertTrue($record['provenance']['is_mock']);
        $this->assertSame(1, EligibilityAssessment::count());

        // Review-panel behaviour: GET reloads the same record and creates nothing.
        foreach ([1, 2] as $attempt) {
            $this->getJson("/api/v1/jobs/{$jobId}/eligibility", self::SPA_HEADERS)
                ->assertStatus(200)
                ->assertJsonPath('eligibility_assessment.id', $record['id'])
                ->assertJsonPath('eligibility_assessment.resume_analysis_id', $analysisId);
        }
        $this->assertSame(1, EligibilityAssessment::count());

        // A resume without a completed analysis must never be used.
        $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $unanalyzedResumeId,
        ], self::SPA_HEADERS)->assertStatus(422);
        $this->assertSame(1, EligibilityAssessment::count());

        // Another user cannot use this resume to create evidence.
        $other = User::factory()->create();
        $this->actingAs($other);
        $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $analyzedResumeId,
        ], self::SPA_HEADERS)->assertStatus(403);
        $this->getJson("/api/v1/jobs/{$jobId}/eligibility", self::SPA_HEADERS)->assertStatus(404);
        $this->assertSame(1, EligibilityAssessment::count());
    }

    public function test_second_explicit_creation_follows_existing_append_latest_wins_policy(): void
    {
        Storage::fake('local');
        $user = User::factory()->create();
        $this->loginAs($user);

        $resumeId = $this->uploadCv('analyzed-cv.docx');
        $jobId = $this->createJob();

        $firstAnalysis = $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201)->json('analysis.id');

        $first = $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201)->json('eligibility_assessment');

        // Make the second explicit record unambiguously newer for latest().
        $this->travel(1)->seconds();

        $secondAnalysis = $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201)->json('analysis.id');

        $second = $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201)->json('eligibility_assessment');

        $this->assertNotSame($first['id'], $second['id']);
        $this->assertSame($firstAnalysis, $first['resume_analysis_id']);
        $this->assertSame($secondAnalysis, $second['resume_analysis_id']);
        $this->assertSame(2, EligibilityAssessment::count());

        // The review endpoint follows the backend's latest-record policy.
        $this->getJson("/api/v1/jobs/{$jobId}/eligibility", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('eligibility_assessment.id', $second['id'])
            ->assertJsonPath('eligibility_assessment.resume_analysis_id', $secondAnalysis);
    }
}
