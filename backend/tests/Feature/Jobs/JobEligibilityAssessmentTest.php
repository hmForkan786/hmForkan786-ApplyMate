<?php

namespace Tests\Feature\Jobs;

use App\Models\Application;
use App\Models\Education;
use App\Models\Experience;
use App\Models\JobListing;
use App\Models\ResumeAnalysis;
use App\Models\SavedSearch;
use App\Models\User;
use App\Services\SavedSearchAlertService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.8: Structured, evidence-based eligibility assessment.
 *
 * - Categories/statuses derived from available evidence only (no fabrication).
 * - Distinguishes confirmed facts vs inferred matches; Missing vs Unknown.
 * - Potential blockers only when explicitly supported by evidence.
 */
class JobEligibilityAssessmentTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeJob(array $overrides = []): JobListing
    {
        return JobListing::create(array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Engineer',
            'description' => 'General role.',
            'location' => 'Berlin',
            'country' => 'DE',
        ], $overrides));
    }

    /**
     * @param array<int, array<string,mixed>> $assessment
     * @return array<string,mixed>|null
     */
    private function findCategory(array $assessment, string $category): ?array
    {
        foreach ($assessment as $item) {
            if (($item['category'] ?? null) === $category) {
                return $item;
            }
        }
        return null;
    }

    public function test_required_and_preferred_skills_assessment_met_missing_and_unknown(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'DE']);
        $this->loginAs($user);

        $metJob = $this->makeJob([
            'title' => 'Backend Dev',
            'required_skills' => ['PHP', 'Laravel'],
            'preferred_skills' => ['Docker'],
            'description' => 'PHP Laravel role.',
        ]);
        $resp = $this->getJson("/api/v1/jobs/{$metJob->id}", self::SPA_HEADERS)->assertStatus(200);
        $assessment = $resp->json('match.eligibility_assessment');
        $req = $this->findCategory($assessment, 'required_skills');
        $pref = $this->findCategory($assessment, 'preferred_skills');
        $this->assertSame('met', $req['status']);
        $this->assertSame('confirmed', $req['source']);
        $this->assertNotEmpty($req['evidence']);
        $this->assertSame('missing', $pref['status']); // preferred stated but not evidenced
        $this->assertNotEmpty($pref['notes']);

        $missingJob = $this->makeJob([
            'title' => 'Backend Dev 2',
            'required_skills' => ['PHP', 'Go'],
            'description' => 'PHP Go role.',
        ]);
        $resp2 = $this->getJson("/api/v1/jobs/{$missingJob->id}", self::SPA_HEADERS)->assertStatus(200);
        $req2 = $this->findCategory($resp2->json('match.eligibility_assessment'), 'required_skills');
        $this->assertSame('missing', $req2['status']);
        $this->assertStringContainsString('Go', implode(' ', $req2['evidence'] ?? []));

        $unknownJob = $this->makeJob([
            'title' => 'Generalist',
            'description' => 'Help with various tasks.',
            'requirements' => null,
        ]);
        $resp3 = $this->getJson("/api/v1/jobs/{$unknownJob->id}", self::SPA_HEADERS)->assertStatus(200);
        $req3 = $this->findCategory($resp3->json('match.eligibility_assessment'), 'required_skills');
        $pref3 = $this->findCategory($resp3->json('match.eligibility_assessment'), 'preferred_skills');
        $this->assertSame('unknown', $req3['status']);
        $this->assertSame('unknown', $pref3['status']);
        $this->assertNotEmpty($req3['evidence']);
    }

    public function test_education_experience_and_language_assessments_with_evidence_and_unknowns(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'DE']);
        Education::create([
            'user_id' => $user->id,
            'institution' => 'Uni',
            'degree' => 'BSc',
            'field_of_study' => 'CS',
            'start_date' => '2018-01-01',
            'end_date' => '2021-01-01',
        ]);
        Experience::create([
            'user_id' => $user->id,
            'company' => 'Co',
            'title' => 'Dev',
            'start_date' => '2020-01-01',
            'end_date' => '2024-01-01',
            'is_current' => false,
        ]);
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'Senior Dev',
            'description' => 'Requires Bachelor degree in computer science, 3+ years of experience, fluent English required.',
            'requirements' => 'Bachelor degree, 3+ years experience, English.',
        ]);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200);
        $assessment = $resp->json('match.eligibility_assessment');

        $edu = $this->findCategory($assessment, 'education');
        $exp = $this->findCategory($assessment, 'experience');
        $lang = $this->findCategory($assessment, 'language');

        $this->assertSame('met', $edu['status']);
        $this->assertSame('inferred', $edu['source']);
        $this->assertNotEmpty($edu['evidence']);

        $this->assertSame('met', $exp['status']); // ~4 years recorded vs 3+ required
        $this->assertStringContainsString('3', implode(' ', $exp['evidence'] ?? []));
        $this->assertStringContainsString('year', strtolower(implode(' ', $exp['evidence'] ?? [])));

        $this->assertSame('unknown', $lang['status']); // no candidate language evidence
        $this->assertStringContainsString('English', implode(' ', $lang['evidence'] ?? []));
        $this->assertNotEmpty($lang['notes']);
    }

    public function test_incomplete_profile_missing_evidence_and_unknown_requirements(): void
    {
        $user = User::factory()->create(); // no profile, no education/experience
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'Role',
            'description' => 'Bachelor degree and 5 years experience required. Must be authorized to work in Germany.',
            'requirements' => 'Degree, 5 years, work authorization in Germany.',
            'country' => 'DE',
            'remote_type' => 'on_site',
        ]);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200);
        $assessment = $resp->json('match.eligibility_assessment');

        $edu = $this->findCategory($assessment, 'education');
        $exp = $this->findCategory($assessment, 'experience');
        $lang = $this->findCategory($assessment, 'language');

        $this->assertSame('unknown', $edu['status']);
        $this->assertStringContainsString('insufficient', strtolower(implode(' ', $edu['notes'] ?? [])));
        $this->assertSame('unknown', $exp['status']);
        $this->assertSame('unknown', $lang['status']); // no explicit language detected beyond text? "authorized..." not language
        $this->assertNotEmpty($lang['evidence']);

        // No explicit education/experience/language in a different job -> unknown (insufficient evidence of requirement)
        $plain = $this->makeJob(['title' => 'Plain', 'description' => 'Do work.', 'requirements' => null]);
        $resp2 = $this->getJson("/api/v1/jobs/{$plain->id}", self::SPA_HEADERS)->assertStatus(200);
        $a2 = $resp2->json('match.eligibility_assessment');
        $this->assertSame('unknown', $this->findCategory($a2, 'education')['status']);
        $this->assertSame('unknown', $this->findCategory($a2, 'experience')['status']);
        $this->assertSame('unknown', $this->findCategory($a2, 'language')['status']);
    }

    public function test_work_authorization_location_and_sponsorship_explicit_blockers_and_statuses(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'US', 'location' => 'New York']);
        $this->loginAs($user);

        // Explicit restriction + cross-border -> potential blocker
        $restricted = $this->makeJob([
            'country' => 'DE',
            'remote_type' => 'on_site',
            'description' => 'Must be authorized to work in Germany. Onsite in Berlin.',
            'sponsorship_status' => 'unavailable',
            'sponsorship_evidence' => 'No visa sponsorship provided.',
        ]);
        $resp = $this->getJson("/api/v1/jobs/{$restricted->id}", self::SPA_HEADERS)->assertStatus(200);
        $a = $resp->json('match.eligibility_assessment');
        $work = $this->findCategory($a, 'work_authorization_location');
        $spon = $this->findCategory($a, 'sponsorship');
        $this->assertSame('potential_blocker', $work['status']);
        $this->assertSame('potential_blocker', $spon['status']); // unavailable + cross-border
        $this->assertStringContainsString('No visa sponsorship', implode(' ', $spon['evidence'] ?? []));
        $this->assertNotEmpty($work['notes']);

        // Sponsorship supported -> met
        $supported = $this->makeJob([
            'country' => 'DE',
            'remote_type' => 'hybrid',
            'sponsorship_status' => 'supported',
            'sponsorship_evidence' => 'Visa sponsorship available.',
        ]);
        $resp2 = $this->getJson("/api/v1/jobs/{$supported->id}", self::SPA_HEADERS)->assertStatus(200);
        $spon2 = $this->findCategory($resp2->json('match.eligibility_assessment'), 'sponsorship');
        $this->assertSame('met', $spon2['status']);
        $this->assertSame('confirmed', $spon2['source']);

        // Unknown sponsorship -> unknown (no fabricated claim)
        $unknown = $this->makeJob([
            'country' => 'DE',
            'remote_type' => 'on_site',
            'sponsorship_status' => 'unknown',
        ]);
        $resp3 = $this->getJson("/api/v1/jobs/{$unknown->id}", self::SPA_HEADERS)->assertStatus(200);
        $spon3 = $this->findCategory($resp3->json('match.eligibility_assessment'), 'sponsorship');
        $this->assertSame('unknown', $spon3['status']);

        // Same-country/location match -> met for work auth/location
        $same = $this->makeJob([
            'country' => 'US',
            'remote_type' => 'on_site',
            'location' => 'New York',
            'sponsorship_status' => 'unavailable',
        ]);
        $resp4 = $this->getJson("/api/v1/jobs/{$same->id}", self::SPA_HEADERS)->assertStatus(200);
        $work4 = $this->findCategory($resp4->json('match.eligibility_assessment'), 'work_authorization_location');
        $spon4 = $this->findCategory($resp4->json('match.eligibility_assessment'), 'sponsorship');
        $this->assertSame('met', $work4['status']);
        $this->assertSame('missing', $spon4['status']); // explicitly unavailable but not cross-border blocker
    }

    public function test_regressions_for_matching_recommendations_details_applications_and_saved_searches(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);
        $this->loginAs($user);

        $job = $this->makeJob([
            'title' => 'PHP Engineer',
            'requirements' => 'PHP, Laravel.',
            'required_skills' => ['PHP'],
            'country' => 'US',
        ]);

        // Job detail includes preserved match fields + eligibility assessment
        $detail = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS)->assertStatus(200);
        $this->assertIsInt($detail->json('match.score'));
        $this->assertIsArray($detail->json('match.matched_skills'));
        $this->assertIsArray($detail->json('match.eligibility_assessment'));
        $this->assertCount(7, $detail->json('match.eligibility_assessment'));

        // Recommended endpoint behavior preserved and includes assessment
        $rec = $this->getJson('/api/v1/jobs/recommended?per_page=50', self::SPA_HEADERS)->assertStatus(200);
        $row = collect($rec->json('data'))->firstWhere('job.id', $job->id);
        $this->assertNotNull($row);
        $this->assertArrayHasKey('score', $row['match']);
        $this->assertArrayHasKey('eligibility_assessment', $row['match']);

        // Applications flow preserved
        $app = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id], self::SPA_HEADERS)->assertStatus(201);
        $appId = $app->json('application.id');
        $this->getJson("/api/v1/applications/{$appId}", self::SPA_HEADERS)->assertStatus(200)->assertJsonPath('application.job_listing_id', $job->id);

        // Saved search flow preserved
        $this->postJson('/api/v1/saved-searches', [
            'name' => 'Eligibility Regression',
            'criteria' => ['q' => 'PHP'],
            'alerts_enabled' => false,
        ], self::SPA_HEADERS)->assertStatus(201);
        $this->assertSame(1, SavedSearch::where('user_id', $user->id)->count());
    }
}
