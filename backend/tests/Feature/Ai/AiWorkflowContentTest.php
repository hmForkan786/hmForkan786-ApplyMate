<?php

namespace Tests\Feature\Ai;

use App\Models\AiSetting;
use App\Models\Application;
use App\Models\JobListing;
use App\Models\Profile;
use App\Models\Resume;
use App\Models\User;
use App\Services\ApplicationPreparationService;
use App\Services\ResumeAnalysisService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Storage;
use PhpOffice\PhpWord\IOFactory as PhpWordFactory;
use PhpOffice\PhpWord\PhpWord;
use Tests\TestCase;

/**
 * Workflow-shape tests using local HTTP fakes with real-shaped JSON. These are
 * not live AI acceptance tests; they verify fact discipline and provenance.
 */
class AiWorkflowContentTest extends TestCase
{
    use RefreshDatabase;

    private function configureProvider(): void
    {
        $settings = AiSetting::current();
        $settings->update([
            'active_provider' => 'openrouter',
            'active_model' => 'stub-model',
            'fallback_provider' => '',
            'api_keys' => ['openrouter' => 'synthetic-key'],
        ]);
    }

    private function syntheticResume(User $user): Resume
    {
        Storage::fake('local');
        Storage::disk('local')->makeDirectory('resumes');

        $document = new PhpWord();
        $section = $document->addSection();
        foreach ([
            'Summary: PHP developer with five years of backend experience.',
            'Skills: PHP, Laravel',
            'Experience:',
            'ACME|Engineer|2020-2023|Built JSON APIs',
        ] as $line) {
            $section->addText($line);
        }

        $path = Storage::disk('local')->path('resumes/synthetic.docx');
        PhpWordFactory::createWriter($document, 'Word2007')->save($path);

        return $user->resumes()->create([
            'original_name' => 'synthetic.docx',
            'stored_path' => 'resumes/synthetic.docx',
            'mime_type' => 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
            'size' => filesize($path),
        ]);
    }

    public function test_resume_analysis_uses_only_cv_facts_and_reports_job_gaps(): void
    {
        $this->configureProvider();
        $user = User::factory()->create();
        Profile::create(['user_id' => $user->id, 'skills' => [], 'summary' => null]);
        $resume = $this->syntheticResume($user);

        $analysisJson = json_encode([
            'summary' => 'PHP developer with five years of backend experience.',
            'strengths' => ['Backend APIs'],
            'skills' => ['PHP', 'Laravel'],
            'job_titles' => ['Engineer'],
            'education' => [],
            'experience' => [[
                'company' => 'ACME',
                'title' => 'Engineer',
                'start' => '2020',
                'end' => '2023',
                'description' => 'Built JSON APIs',
            ]],
            'achievements' => [],
            'keywords' => ['php', 'laravel'],
            'missing_info' => ['Docker was not evidenced in the CV text.'],
            'improvements' => ['Add explicit Docker experience if accurate.'],
            'job_description_comparison' => [
                'matched' => ['PHP'],
                'missing' => ['Docker'],
                'notes' => ['Docker is required by the job but not present in the CV.'],
            ],
        ]);

        $captured = [];
        Http::fake([
            '*' => function ($request) use (&$captured, $analysisJson) {
                $captured[] = json_decode($request->body(), true);

                return Http::response([
                    'choices' => [['message' => ['content' => $analysisJson]]],
                    'model' => 'stub-model',
                    'usage' => ['prompt_tokens' => 100, 'completion_tokens' => 80, 'total_tokens' => 180],
                ], 200);
            },
        ]);

        $analysis = app(ResumeAnalysisService::class)->analyze(
            $user,
            $resume,
            'We need PHP and Docker experience.',
        );

        $this->assertSame('openrouter', $analysis->generated_by_provider);
        $this->assertSame('stub-model', $analysis->generated_by_model);
        $this->assertFalse((bool) $analysis->is_mock);
        $this->assertSame(['PHP', 'Laravel'], $analysis->extracted['skills']);
        $this->assertSame([], $analysis->extracted['education']);
        $this->assertContains('Docker was not evidenced in the CV text.', $analysis->extracted['missing_info']);
        $this->assertSame(['PHP'], $analysis->extracted['job_description_comparison']['matched']);
        $this->assertSame(['Docker'], $analysis->extracted['job_description_comparison']['missing']);

        $system = $captured[0]['messages'][0]['content'];
        $this->assertStringContainsString('Never invent education, employment, skills or certifications', $system);
        $this->assertStringContainsString('Separate extracted facts from suggestions', $system);
        $this->assertStringContainsString('We need PHP and Docker experience.', $captured[0]['messages'][1]['content']);
    }

    public function test_cover_letter_draft_uses_supplied_facts_and_records_provider(): void
    {
        $this->configureProvider();
        $user = User::factory()->create(['name' => 'Synthetic Candidate']);
        Profile::create([
            'user_id' => $user->id,
            'summary' => 'PHP developer.',
            'skills' => ['PHP'],
        ]);
        $job = JobListing::create([
            'company_name' => 'Synthetic Employer',
            'title' => 'Backend Engineer',
            'location' => 'Remote',
            'employment_type' => 'full-time',
            'description' => 'Build PHP services.',
            'requirements' => 'PHP experience.',
        ]);
        $application = Application::create([
            'user_id' => $user->id,
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);

        $draftJson = json_encode([
            'summary' => 'PHP developer.',
            'skills_to_highlight' => ['PHP'],
            'experience_bullets' => [],
            'cover_letter' => "Dear hiring manager,\n\nI have PHP experience for this role.\n\nSincerely,\n[Review name]",
            'screening_answers' => [],
            'notes' => 'AI draft from supplied profile facts only; no education claimed.',
            'missing_info' => ['No verified education or certifications were supplied.'],
        ]);

        $captured = [];
        Http::fake([
            '*' => function ($request) use (&$captured, $draftJson) {
                $captured[] = json_decode($request->body(), true);

                return Http::response([
                    'choices' => [['message' => ['content' => $draftJson]]],
                    'model' => 'stub-model',
                ], 200);
            },
        ]);

        $preparation = app(ApplicationPreparationService::class)->prepare($user, $application);

        $this->assertSame('openrouter', $preparation->content['generated_by_provider']);
        $this->assertSame('stub-model', $preparation->content['generated_by_model']);
        $this->assertFalse((bool) $preparation->content['is_mock_draft']);
        $this->assertSame(['PHP'], $preparation->content['skills_to_highlight']);
        $this->assertSame([], $preparation->content['experience_bullets']);
        $this->assertStringContainsString('no education claimed', $preparation->content['notes']);
        $this->assertNotEmpty($preparation->content['cover_letter']);

        $system = $captured[0]['messages'][0]['content'];
        $this->assertStringContainsString('Never invent work experience, education, skills or certifications', $system);
        $this->assertStringContainsString('reviewable draft', $system);
        $this->assertStringContainsString('Synthetic Candidate', $captured[0]['messages'][1]['content']);
    }
}
