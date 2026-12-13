<?php

namespace Tests\Feature\Applications;

use App\Models\Application;
use App\Models\BrowserTask;
use App\Models\JobListing;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Phase 5.3: Application Execution Assistant & Submission Safety.
 */
class ApplicationExecutionAssistantTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
    }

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
            'title' => 'Backend Engineer',
            'description' => 'Build reliable PHP APIs.',
            'location' => 'Berlin',
            'country' => 'DE',
            'source_url' => 'https://example.com/jobs/1',
        ], $overrides));
    }

    private function createApp(User $user, JobListing $job): Application
    {
        $this->actingAs($user);
        $resp = $this->postJson('/api/v1/applications', [
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ], self::SPA_HEADERS)->assertStatus(201);
        return Application::find($resp->json('application.id'));
    }

    public function test_execution_requires_auth_and_enforces_ownership(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $job = $this->makeJob();
        $this->actingAs($owner);
        $appModel = Application::create([
            'user_id' => $owner->id,
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);
        $this->app['auth']->forgetGuards();

        // Unauthenticated
        $this->getJson("/api/v1/applications/{$appModel->id}/execution", self::SPA_HEADERS)->assertStatus(401);

        $this->actingAs($other);
        $this->getJson("/api/v1/applications/{$appModel->id}/execution", self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/applications/{$appModel->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(403);
        $this->patchJson("/api/v1/applications/{$appModel->id}/execution", ['manual_notes' => 'x'], self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/applications/{$appModel->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'awaiting_user_action',
        ], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_prepare_builds_mapping_and_analyzes_form_read_only(): void
    {
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'task_type' => 'analyze_apply_form',
                'analysis' => [
                    'supported' => true,
                    'blockers' => [],
                    'fields' => [
                        ['tag' => 'input', 'type' => 'text', 'name' => 'full_name', 'id' => 'name', 'label' => 'Full name', 'placeholder' => '', 'required' => true],
                        ['tag' => 'input', 'type' => 'email', 'name' => 'email', 'id' => 'email', 'label' => 'Email', 'placeholder' => '', 'required' => true],
                    ],
                    'manual_steps' => [],
                ],
            ], 200),
        ]);

        $user = User::factory()->create(['name' => 'Jane Doe']);
        $user->profile()->create(['phone' => '12345', 'location' => 'Berlin']);
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);

        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)
            ->assertStatus(201);

        $exec = $resp->json('execution');
        $this->assertSame($app->id, $exec['application_id']);
        $this->assertContains($exec['execution_status'], ['prepared', 'awaiting_user_action']);
        $this->assertSame('https://example.com/jobs/1', $exec['apply_url']);
        $this->assertSame('Jane Doe', $exec['field_mapping']['full_name']['proposed_value']);
        $this->assertSame($user->email, $exec['field_mapping']['email']['proposed_value']);
        $this->assertSame('12345', $exec['field_mapping']['phone']['proposed_value']);
        $this->assertNotNull($exec['field_mapping']['work_authorization']);
        $this->assertSame('manual_required', $exec['field_mapping']['sponsorship']['confidence']);
        $this->assertNotEmpty($resp->json('task.id'));

        // Form analysis merged
        $this->assertIsArray($exec['form_analysis']['fields'] ?? null);
        $this->assertTrue($exec['form_analysis']['supported'] ?? false);

        // Application must not be auto-submitted
        $this->assertNotEquals('applied', $app->fresh()->status);
        $this->assertNull($app->fresh()->applied_date);
    }

    public function test_unsupported_form_blockers_require_manual_action(): void
    {
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'needs_user_action',
                'task_type' => 'analyze_apply_form',
                'needs_user_action' => true,
                'error' => 'Manual action required: captcha_or_challenge',
                'analysis' => [
                    'supported' => false,
                    'blockers' => ['captcha_or_challenge'],
                    'fields' => [['tag' => 'input', 'type' => 'text', 'name' => 'name', 'id' => '', 'label' => 'Name', 'placeholder' => '', 'required' => true]],
                    'manual_steps' => ['Complete CAPTCHA manually.'],
                ],
            ], 200),
        ]);

        $user = User::factory()->create();
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);

        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);
        $exec = $resp->json('execution');
        $this->assertSame('awaiting_user_action', $exec['execution_status']);
        $this->assertContains('captcha_or_challenge', $exec['form_analysis']['blockers']);
        $this->assertFalse($exec['form_analysis']['supported']);
    }

    public function test_review_updates_mapping_without_submitting(): void
    {
        Http::fake(['127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [], 'manual_steps' => []]], 200)]);

        $user = User::factory()->create(['name' => 'John']);
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);
        $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);

        $resp = $this->patchJson("/api/v1/applications/{$app->id}/execution", [
            'field_mapping' => [
                'full_name' => ['proposed_value' => 'John Edited', 'source' => 'user_edited', 'confidence' => 'user_edited', 'editable' => true, 'note' => null],
            ],
            'manual_notes' => 'Reviewed manually.',
        ], self::SPA_HEADERS)->assertStatus(200);

        $exec = $resp->json('execution');
        $this->assertTrue($exec['reviewed']);
        $this->assertSame('John Edited', $exec['field_mapping']['full_name']['proposed_value']);
        $this->assertSame('Reviewed manually.', $exec['manual_notes']);
        $this->assertNotEquals('submitted_confirmed', $exec['execution_status']);
        $this->assertNotEquals('applied', $app->fresh()->status);
    }

    public function test_submission_requires_explicit_confirmation_and_evidence(): void
    {
        Http::fake(['127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [], 'manual_steps' => []]], 200)]);

        $user = User::factory()->create();
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);
        $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);

        // Explicit but no evidence -> must not be confirmed
        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'submitted',
            'evidence' => '',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('awaiting_user_action', $resp->json('execution.execution_status'));
        $this->assertNull($resp->json('execution.confirmation_evidence'));

        // Not explicit -> must not be confirmed
        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => false,
            'outcome' => 'submitted',
            'evidence' => 'Got confirmation email',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertNotEquals('submitted_confirmed', $resp->json('execution.execution_status'));

        // Explicit with evidence -> confirmed
        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'submitted',
            'evidence' => 'Confirmation #ABC123 shown on screen',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('submitted_confirmed', $resp->json('execution.execution_status'));
        $this->assertSame('Confirmation #ABC123 shown on screen', $resp->json('execution.confirmation_evidence'));

        // Still must not auto-mark application as applied/submitted
        $app->refresh();
        $this->assertNotEquals('applied', $app->status);
        $this->assertNull($app->applied_date);
    }

    public function test_failure_and_unknown_outcomes_recorded_safely(): void
    {
        Http::fake(['127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [], 'manual_steps' => []]], 200)]);

        $user = User::factory()->create();
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);
        $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);

        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'failed',
            'error' => 'Form rejected upload',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('failed', $resp->json('execution.execution_status'));

        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'unknown',
            'evidence' => 'Not sure if it went through',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('unknown', $resp->json('execution.execution_status'));
    }

    public function test_prepare_fails_safely_without_apply_url(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob(['source_url' => null]);
        $app = $this->createApp($user, $job);

        $resp = $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);
        $exec = $resp->json('execution');
        $this->assertSame('failed', $exec['execution_status']);
        $this->assertNull($exec['apply_url']);
        $this->assertNotEmpty($exec['errors']);
    }

    public function test_retry_preserves_reviewed_mapping_and_worker_failure_keeps_state(): void
    {
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [['tag' => 'input', 'type' => 'text', 'name' => 'full_name', 'id' => '', 'label' => 'Full name', 'placeholder' => '', 'required' => true]], 'manual_steps' => []],
            ], 200),
        ]);

        $user = User::factory()->create(['name' => 'Jane']);
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);
        $prep = $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);
        $taskId = $prep->json('task.id');

        // Review/edit mapping
        $this->patchJson("/api/v1/applications/{$app->id}/execution", [
            'field_mapping' => [
                'full_name' => ['proposed_value' => 'Jane Edited', 'source' => 'user_edited', 'confidence' => 'user_edited', 'editable' => true, 'note' => null],
            ],
            'manual_notes' => 'keep me',
        ], self::SPA_HEADERS)->assertStatus(200);

        // Simulate worker failure on retry - task result/mapping must remain intact.
        // Set task to failed status first (completed tasks cannot be retried per safety rules).
        \App\Models\BrowserTask::where('id', $taskId)->update(['status' => 'failed']);
        Http::fake(['127.0.0.1:8100/tasks' => Http::response(['status' => 'failed', 'error' => 'timeout'], 200)]);
        $this->postJson("/api/v1/browser-tasks/{$taskId}/retry", [], self::SPA_HEADERS)->assertStatus(202);

        $state = $this->getJson("/api/v1/applications/{$app->id}/execution", self::SPA_HEADERS)->assertStatus(200);
        $exec = $state->json('execution');
        $this->assertSame('Jane Edited', $exec['field_mapping']['full_name']['proposed_value']);
        $this->assertSame('keep me', $exec['manual_notes']);
        $this->assertTrue((bool) $exec['reviewed']);

        // Application status must remain unchanged by execution actions.
        $this->assertNotEquals('applied', $app->fresh()->status);
    }

    public function test_audit_history_is_append_only_chronological_and_records_evidence(): void
    {
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [['tag' => 'input', 'type' => 'text', 'name' => 'full_name', 'id' => '', 'label' => 'Full name', 'placeholder' => '', 'required' => true]], 'manual_steps' => []],
            ], 200),
        ]);

        $user = User::factory()->create(['name' => 'Audit User']);
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);

        $prep = $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);
        $history1 = $prep->json('execution.audit_history');
        $this->assertIsArray($history1);
        $this->assertNotEmpty($history1);
        $this->assertSame('prepared', $history1[0]['event']);
        $this->assertSame($user->id, $history1[0]['actor_id']);
        $this->assertNotEmpty($history1[0]['at']);

        $countAfterPrepare = count($history1);

        // Review/save appends events and must not rewrite prior history
        $rev = $this->patchJson("/api/v1/applications/{$app->id}/execution", [
            'field_mapping' => [
                'full_name' => ['proposed_value' => 'Audit User', 'source' => 'user_edited', 'confidence' => 'user_edited', 'editable' => true, 'note' => null],
            ],
            'manual_notes' => 'note',
        ], self::SPA_HEADERS)->assertStatus(200);
        $history2 = $rev->json('execution.audit_history');
        $this->assertGreaterThanOrEqual($countAfterPrepare + 2, count($history2)); // reviewed + saved
        $this->assertSame($history1[0]['event'], $history2[0]['event']);
        $this->assertSame($history1[0]['at'], $history2[0]['at']);
        $events2 = array_column($history2, 'event');
        $this->assertContains('reviewed', $events2);
        $this->assertContains('saved', $events2);

        // Chronological timestamps
        $times = array_map(fn ($e) => strtotime($e['at']), $history2);
        $sorted = $times;
        sort($sorted);
        $this->assertSame($sorted, $times);

        // Confirm with user-provided evidence (unverified)
        $conf = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'submitted',
            'evidence' => 'Confirmation REF-123',
            'evidence_type' => 'reference_number',
        ], self::SPA_HEADERS)->assertStatus(200);
        $exec = $conf->json('execution');
        $this->assertSame('submitted_confirmed', $exec['execution_status']);
        $this->assertSame('reference_number', $exec['evidence_record']['type']);
        $this->assertSame('Confirmation REF-123', $exec['evidence_record']['description']);
        $this->assertSame($user->id, $exec['evidence_record']['confirmed_by_user_id']);
        $this->assertNotEmpty($exec['evidence_record']['confirmed_at']);
        $this->assertSame('user_reported_unverified', $exec['evidence_record']['verification']);

        $history3 = $exec['audit_history'];
        $this->assertGreaterThan(count($history2), count($history3)); // appended, not rewritten
        $this->assertSame($history2[0]['at'], $history3[0]['at']);
        $last = $history3[count($history3) - 1];
        $this->assertSame('submitted_confirmed', $last['event']);
        $this->assertSame($user->id, $last['actor_id']);
        $this->assertSame('user_reported_unverified', $last['details']['verification']);

        // Fetch again: history remains intact (append-only persistence)
        $again = $this->getJson("/api/v1/applications/{$app->id}/execution", self::SPA_HEADERS)->assertStatus(200);
        $this->assertCount(count($history3), $again->json('execution.audit_history'));
        $this->assertSame($history3[0]['at'], $again->json('execution.audit_history.0.at'));
    }

    public function test_audit_records_failed_and_unknown_outcomes_with_ownership(): void
    {
        Http::fake(['127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'analysis' => ['supported' => true, 'blockers' => [], 'fields' => [], 'manual_steps' => []]], 200)]);

        $user = User::factory()->create();
        $other = User::factory()->create();
        $job = $this->makeJob();
        $app = $this->createApp($user, $job);
        $this->postJson("/api/v1/applications/{$app->id}/execution/prepare", [], self::SPA_HEADERS)->assertStatus(201);

        $failed = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'failed',
            'evidence' => 'Site error page shown',
            'evidence_type' => 'user_reported_note',
            'error' => 'Form crashed',
        ], self::SPA_HEADERS)->assertStatus(200);
        $exec = $failed->json('execution');
        $this->assertSame('failed', $exec['execution_status']);
        $this->assertSame('user_reported_unverified', $exec['evidence_record']['verification']);
        $events = array_column($exec['audit_history'], 'event');
        $this->assertContains('failed', $events);

        $unknown = $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'unknown',
            'evidence' => 'No response seen',
        ], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame('unknown', $unknown->json('execution.execution_status'));
        $this->assertContains('unknown', array_column($unknown->json('execution.audit_history'), 'event'));

        // Ownership: other user cannot read/modify execution or its evidence/history
        $this->actingAs($other);
        $this->getJson("/api/v1/applications/{$app->id}/execution", self::SPA_HEADERS)->assertStatus(403);
        $this->patchJson("/api/v1/applications/{$app->id}/execution", ['manual_notes' => 'hack'], self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/applications/{$app->id}/execution/confirm", [
            'explicit_user_confirmation' => true,
            'outcome' => 'awaiting_user_action',
        ], self::SPA_HEADERS)->assertStatus(403);
    }
}