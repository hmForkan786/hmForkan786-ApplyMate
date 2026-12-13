<?php

namespace Tests\Feature\Profile;

use App\Models\AiSetting;
use App\Models\EligibilityAssessment;
use App\Models\Resume;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use PhpOffice\PhpWord\IOFactory;
use PhpOffice\PhpWord\PhpWord;
use Tests\TestCase;

/**
 * Focused gaps for Profile → Resume → Analysis → Eligibility evidence:
 * real DOCX extraction, mock provenance, no invented qualifications, and
 * persisted, owner-isolated assessment records.
 */
class ProfileResumeEligibilityEvidenceTest extends TestCase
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

    private const CV_TEXT = "Synthetic CV\n"
        ."Name: Synthetic Seeker\n"
        ."Email: synthetic.seeker@example.invalid\n"
        ."Phone: +49 30 0000000\n\n"
        ."Summary: Backend engineer focused on PHP and Laravel APIs.\n\n"
        ."Skills: PHP, Laravel, MySQL, Docker\n\n"
        ."Certifications: Synthetic Cloud Certificate\n\n"
        ."Education:\n"
        ."BSc Computer Science | Synthetic University | 2019\n\n"
        ."Experience:\n"
        ."Synthetic Systems | Backend Developer | 2020-2024 | Built PHP APIs\n";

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

    private function makeDocx(string $contents, string $name = 'synthetic-cv.docx'): UploadedFile
    {
        $path = tempnam(sys_get_temp_dir(), 'applymate-cv-').'.docx';
        $this->tempFiles[] = $path;

        $word = new PhpWord();
        $section = $word->addSection();
        foreach (explode("\n", $contents) as $line) {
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

    private function uploadCv(): int
    {
        $response = $this->post('/api/v1/profile/resumes', [
            'file' => $this->makeDocx(self::CV_TEXT),
        ], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));

        $response->assertStatus(201);

        return (int) $response->json('resume.id');
    }

    /** @return array<string,mixed>|null */
    private function findCategory(array $assessment, string $category): ?array
    {
        foreach ($assessment as $item) {
            if (($item['category'] ?? null) === $category) {
                return $item;
            }
        }

        return null;
    }

    public function test_upload_validation_storage_and_resume_ownership(): void
    {
        Storage::fake('local');
        $owner = User::factory()->create();
        $this->loginAs($owner);

        $this->post('/api/v1/profile/resumes', [
            'file' => UploadedFile::fake()->create('notes.txt', 10, 'text/plain'),
        ], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']))
            ->assertStatus(422);

        $resumeId = $this->uploadCv();
        $resume = Resume::findOrFail($resumeId);
        $this->assertSame($owner->id, $resume->user_id);
        $this->assertSame('synthetic-cv.docx', $resume->original_name);
        $this->assertTrue(Storage::disk('local')->exists($resume->stored_path));

        $this->getJson('/api/v1/profile/resumes', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'resumes');

        $other = User::factory()->create();
        $this->actingAs($other);
        $this->get("/api/v1/profile/resumes/{$resumeId}/download", self::SPA_HEADERS)->assertStatus(403);
        $this->deleteJson("/api/v1/profile/resumes/{$resumeId}", [], self::SPA_HEADERS)->assertStatus(403);
        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(403);

        Storage::disk('local')->assertExists($resume->stored_path);
    }

    public function test_mock_analysis_structure_provenance_and_no_invented_qualifications(): void
    {
        Storage::fake('local');
        $user = User::factory()->create();
        $this->loginAs($user);
        $resumeId = $this->uploadCv();

        $response = $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        $response->assertJsonPath('analysis.generated_by_provider', 'mock');
        $response->assertJsonPath('analysis.is_mock', true);
        $response->assertJsonPath('analysis.extracted.analysis_mode', 'mock');
        $this->assertSame('mock-model', $response->json('analysis.generated_by_model'));
        $this->assertIsArray($response->json('analysis.extracted.skills'));
        $this->assertContains('PHP', $response->json('analysis.extracted.skills'));
        $this->assertContains('Laravel', $response->json('analysis.extracted.skills'));
        $this->assertContains('Docker', $response->json('analysis.extracted.skills'));
        $this->assertNotContains('AWS', $response->json('analysis.extracted.skills'));
        $this->assertSame('BSc', $response->json('analysis.extracted.education.0.degree'));
        $this->assertSame('Synthetic University', $response->json('analysis.extracted.education.0.institution'));
        $this->assertSame('Backend Developer', $response->json('analysis.extracted.experience.0.title'));
        $this->assertNotEmpty($response->json('analysis.extracted.missing_info'));
        $this->assertStringContainsString('Mock', (string) $response->json('analysis.extracted.provider_note'));

        $latest = $this->getJson('/api/v1/profile/resume-analysis/latest', self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertSame('mock', $latest->json('analysis.generated_by_provider'));
        $this->assertTrue($latest->json('analysis.is_mock'));

        $history = $this->getJson('/api/v1/profile/resume-analysis/history', self::SPA_HEADERS)->assertStatus(200);
        $history->assertJsonCount(1, 'analyses');
    }

    public function test_unreadable_empty_document_returns_422(): void
    {
        Storage::fake('local');
        $user = User::factory()->create();
        $this->loginAs($user);

        $upload = $this->post('/api/v1/profile/resumes', [
            'file' => $this->makeDocx('', 'empty-cv.docx'),
        ], array_merge(self::SPA_HEADERS, ['Accept' => 'application/json']));
        $upload->assertStatus(201);

        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $upload->json('resume.id'),
        ], self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_eligibility_evidence_persists_with_explainable_and_owner_isolated_data(): void
    {
        // This legacy workflow test exercises the credential-free mock path.
        AiSetting::current()->update([
            'active_provider' => 'mock',
            'active_model' => 'mock-model',
            'fallback_provider' => '',
        ]);

        Storage::fake('local');
        $owner = User::factory()->create();
        $this->loginAs($owner);

        $this->putJson('/api/v1/profile', [
            'name' => 'Synthetic Seeker',
            'country' => 'DE',
            'location' => 'Berlin',
            'summary' => 'Backend engineer focused on PHP and Laravel APIs.',
            'skills' => ['PHP', 'Laravel'],
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->postJson('/api/v1/profile/educations', [
            'institution' => 'Synthetic University',
            'degree' => 'BSc',
            'field_of_study' => 'Computer Science',
            'start_date' => '2015-09-01',
            'end_date' => '2019-06-30',
        ], self::SPA_HEADERS)->assertStatus(201);

        $this->postJson('/api/v1/profile/experiences', [
            'company' => 'Synthetic Systems',
            'title' => 'Backend Developer',
            'start_date' => '2020-01-01',
            'end_date' => '2024-12-31',
            'is_current' => false,
            'description' => 'Built PHP APIs.',
        ], self::SPA_HEADERS)->assertStatus(201);

        $resumeId = $this->uploadCv();
        $job = $this->postJson('/api/v1/jobs', [
            'company_name' => 'Synthetic Labs DE',
            'title' => 'Backend PHP Engineer',
            'description' => 'PHP and Laravel APIs. Bachelor degree, 3+ years experience, fluent English.',
            'requirements' => 'PHP, Laravel, AWS; Bachelor degree; 3+ years experience; English.',
            'required_skills' => ['PHP', 'Laravel', 'AWS'],
            'preferred_skills' => ['Docker'],
            'country' => 'DE',
            'location' => 'Berlin',
            'remote_type' => 'hybrid',
            'sponsorship_status' => 'unknown',
        ], self::SPA_HEADERS)->assertStatus(201)->json('job');
        $jobId = (int) $job['id'];

        // No analysis snapshot yet: eligibility must not silently infer one.
        $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(422);

        $this->postJson('/api/v1/profile/resume-analysis/analyze', [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        $created = $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(201);

        $record = $created->json('eligibility_assessment');
        $this->assertSame($owner->id, $record['user_id']);
        $this->assertSame($jobId, $record['job_listing_id']);
        $this->assertSame($resumeId, $record['resume_id']);
        $this->assertNotNull($record['resume_analysis_id']);
        $this->assertSame('mock', $record['provenance']['generated_by_provider']);
        $this->assertTrue($record['provenance']['is_mock']);
        $this->assertStringContainsString('suggestions are excluded', $record['provenance']['evidence_policy']);

        $data = $record['data'];
        $this->assertContains('PHP', $data['matched_skills']);
        $this->assertContains('Laravel', $data['matched_skills']);
        $this->assertContains('AWS', $data['missing_skills']);
        $this->assertNotEmpty($data['eligibility_summary']['reason']);

        $required = $this->findCategory($data['eligibility_assessment'], 'required_skills');
        $education = $this->findCategory($data['eligibility_assessment'], 'education');
        $experience = $this->findCategory($data['eligibility_assessment'], 'experience');
        $language = $this->findCategory($data['eligibility_assessment'], 'language');
        $this->assertNotNull($required);
        $this->assertSame('missing', $required['status']);
        $this->assertStringContainsString('AWS', implode(' ', $required['evidence']));
        $this->assertSame('met', $education['status']);
        $this->assertSame('inferred', $education['source']);
        $this->assertSame('met', $experience['status']);
        $this->assertSame('unknown', $language['status']);

        $assessmentId = (int) $record['id'];
        $this->getJson("/api/v1/jobs/{$jobId}/eligibility", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('eligibility_assessment.id', $assessmentId);
        $this->getJson("/api/v1/eligibility-assessments/{$assessmentId}", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('eligibility_assessment.resume_id', $resumeId);
        $this->assertSame(1, EligibilityAssessment::count());

        $other = User::factory()->create();
        $this->actingAs($other);
        $this->getJson("/api/v1/eligibility-assessments/{$assessmentId}", self::SPA_HEADERS)->assertStatus(403);
        $this->getJson("/api/v1/jobs/{$jobId}/eligibility", self::SPA_HEADERS)->assertStatus(404);
        $this->postJson("/api/v1/jobs/{$jobId}/eligibility", [
            'resume_id' => $resumeId,
        ], self::SPA_HEADERS)->assertStatus(403);
        $this->assertSame(1, EligibilityAssessment::count());
    }
}
