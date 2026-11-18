<?php

namespace App\Services;

use App\Jobs\RunBrowserTask;
use App\Models\Application;
use App\Models\BrowserTask;
use App\Models\JobListing;
use App\Models\User;
use App\Services\JobImport\UrlSafety;
use Illuminate\Support\Arr;

/**
 * Application Execution Assistant (guided, manual-only).
 *
 * Builds deterministic, reviewable field mappings from existing profile/resume/
 * application/job records and tracks execution state using BrowserTask records.
 * Never submits applications automatically, never bypasses CAPTCHA/Cloudflare/
 * login/anti-bot, and never fabricates answers or qualifications.
 *
 * Execution statuses (distinct): prepared, awaiting_user_action,
 * submitted_confirmed, failed, unknown.
 */
class ApplicationExecutionService
{
    public const STATUS_PREPARED = 'prepared';
    public const STATUS_AWAITING_USER_ACTION = 'awaiting_user_action';
    public const STATUS_SUBMITTED_CONFIRMED = 'submitted_confirmed';
    public const STATUS_FAILED = 'failed';
    public const STATUS_UNKNOWN = 'unknown';

    /**
     * Start/prepare execution assistance for an application.
     * Creates a BrowserTask (analyze_apply_form) for the job's apply URL and
     * stores a proposed, reviewable mapping in the task result.
     *
     * @return array<string,mixed>
     */
    public function prepare(User $user, Application $application): array
    {
        $application->loadMissing(['jobListing.source', 'resume']);
        $job = $application->jobListing;

        $applyUrl = $this->resolveApplyUrl($application, $job);
        $execution = $this->baseExecutionState($application, $job, $applyUrl);

        if (! $applyUrl) {
            $execution['execution_status'] = self::STATUS_FAILED;
            $execution['errors'][] = 'No valid external apply URL is available for this job.';
            $execution['manual_actions_required'][] = 'Find the official application link and apply manually.';
            $execution['supported_steps'][] = 'Review prepared materials in ApplyMate.';
            $this->appendAuditEvent($execution, 'prepared', $user, [
                'status' => self::STATUS_FAILED,
                'reason' => 'missing_or_unsafe_apply_url',
            ]);
            $this->appendAuditEvent($execution, 'failed', $user, [
                'status' => self::STATUS_FAILED,
                'message' => $execution['errors'][0],
            ]);
            $task = $this->storeExecutionTask($user, $application, $job, $applyUrl, $execution, 'failed');
            return $this->formatResponse($task, $execution);
        }

        // Build deterministic mapping proposal from existing records (no fabrication).
        $execution['field_mapping'] = $this->buildMapping($user, $application, $job);
        $execution['supported_steps'] = [
            'Resolved safe external apply URL.',
            'Proposed field mapping from existing profile/resume/application data (review required).',
            'Queued read-only form analysis via browser worker.',
        ];
        $execution['manual_actions_required'] = [
            'Review and edit every proposed value before use.',
            'Complete login, CAPTCHA, Cloudflare, and anti-bot checks manually.',
            'Submit the application yourself on the external site; ApplyMate never auto-submits.',
            'Provide explicit confirmation with evidence only after actual submission.',
        ];
        $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
        $this->appendAuditEvent($execution, 'prepared', $user, [
            'status' => self::STATUS_AWAITING_USER_ACTION,
            'apply_url' => $applyUrl,
            'mapping_fields' => array_keys($execution['field_mapping']),
        ]);

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'execution_assist',
            'url' => $applyUrl,
            'status' => 'queued',
            'queued_at' => now(),
            'result' => [
                'execution' => $execution,
                'application_id' => $application->id,
                'job_id' => $job?->id,
            ],
        ]);

        // Best-effort: dispatch read-only form analysis. If worker is unavailable
        // the task/job will fail safely and state remains awaiting manual action.
        try {
            RunBrowserTask::dispatch($task->id);
        } catch (\Throwable $e) {
            // Keep prepared/awaiting state; worker can be retried from task history.
            $execution['warnings'][] = 'Could not queue browser analysis; proceed with manual review.';
            $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            $this->appendAuditEvent($execution, 'awaiting_user_action', $user, [
                'status' => self::STATUS_AWAITING_USER_ACTION,
                'reason' => 'analysis_queue_failed',
            ]);
            $task->update(['result' => array_merge($task->result ?? [], ['execution' => $execution])]);
        }

        $task = $task->fresh();
        $execution = $this->syncExecutionFromTask($task, $user);
        $this->persistExecution($task, $execution);
        return $this->formatResponse($task->fresh(), $execution);
    }

    /**
     * Get latest execution state for an application (ownership enforced by caller).
     *
     * @return array<string,mixed>
     */
    public function get(User $user, Application $application): array
    {
        $task = $this->latestTask($user, $application);
        if (! $task) {
            $application->loadMissing(['jobListing.source', 'resume']);
            $execution = $this->baseExecutionState($application, $application->jobListing, $this->resolveApplyUrl($application, $application->jobListing));
            $execution['execution_status'] = self::STATUS_UNKNOWN;
            $execution['warnings'][] = 'No execution assistance has been started for this application yet.';
            $this->appendAuditEvent($execution, 'unknown', $user, ['status' => self::STATUS_UNKNOWN, 'reason' => 'not_started']);
            return ['execution' => $execution, 'task' => null];
        }
        $execution = $this->syncExecutionFromTask($task, $user);
        // Persist any one-time derived events (e.g. analyzed) without rewriting history.
        $this->persistExecution($task, $execution);
        $task = $task->fresh();
        return $this->formatResponse($task, $execution);
    }

    /**
     * Update reviewed/edited mapping and manual notes. Never marks submitted.
     *
     * @param array<string,mixed> $payload
     * @return array<string,mixed>
     */
    public function review(User $user, Application $application, array $payload): array
    {
        $task = $this->requireTask($user, $application);
        $execution = $this->syncExecutionFromTask($task, $user);

        $changed = [];
        // User may edit proposed values; we store them as reviewed mapping.
        if (array_key_exists('field_mapping', $payload) && is_array($payload['field_mapping'])) {
            $execution['field_mapping'] = $this->sanitizeMapping($payload['field_mapping']);
            $execution['reviewed'] = true;
            $execution['reviewed_at'] = now()->toIso8601String();
            $changed[] = 'field_mapping';
        }
        if (array_key_exists('manual_notes', $payload)) {
            $execution['manual_notes'] = is_string($payload['manual_notes']) ? mb_substr($payload['manual_notes'], 0, 4000) : null;
            $changed[] = 'manual_notes';
        }
        if (array_key_exists('manual_actions_required', $payload) && is_array($payload['manual_actions_required'])) {
            $execution['manual_actions_required'] = array_values(array_filter(array_map(
                fn ($v) => is_string($v) ? mb_substr($v, 0, 300) : null,
                $payload['manual_actions_required']
            )));
            $changed[] = 'manual_actions_required';
        }

        // Keep status consistent: cannot become submitted_confirmed here.
        if (($execution['execution_status'] ?? '') === self::STATUS_SUBMITTED_CONFIRMED) {
            // preserve confirmed status only if evidence still present; otherwise downgrade
            if (empty($execution['confirmation_evidence'])) {
                $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            }
        } elseif (! in_array($execution['execution_status'] ?? '', [self::STATUS_FAILED], true)) {
            // Prepared/unknown become awaiting user action once review context exists.
            $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
        }

        // Append-only audit: reviewed/saved lifecycle events (never rewrite history).
        $this->appendAuditEvent($execution, 'reviewed', $user, [
            'status' => $execution['execution_status'],
            'changed' => $changed,
        ]);
        $this->appendAuditEvent($execution, 'saved', $user, [
            'status' => $execution['execution_status'],
            'changed' => $changed,
        ]);

        $this->persistExecution($task, $execution);
        return $this->formatResponse($task->fresh(), $execution);
    }

    /**
     * Record explicit user confirmation. Submission confirmation requires
     * explicit approval AND verifiable user-provided evidence; without evidence
     * it is recorded as awaiting_user_action/failed as appropriate.
     *
     * @param array<string,mixed> $payload
     * @return array<string,mixed>
     */
    public function confirm(User $user, Application $application, array $payload): array
    {
        $task = $this->requireTask($user, $application);
        $execution = $this->syncExecutionFromTask($task, $user);

        $explicit = (bool) ($payload['explicit_user_confirmation'] ?? false);
        $outcome = (string) ($payload['outcome'] ?? '');
        $evidence = isset($payload['evidence']) && is_string($payload['evidence']) ? trim($payload['evidence']) : '';
        $evidenceType = isset($payload['evidence_type']) && is_string($payload['evidence_type'])
            ? mb_substr(trim($payload['evidence_type']), 0, 60)
            : 'user_reported_note';

        if (! $explicit) {
            $execution['errors'][] = 'Explicit user confirmation is required. No changes were recorded as submitted.';
            $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            $this->appendAuditEvent($execution, 'awaiting_user_action', $user, [
                'status' => self::STATUS_AWAITING_USER_ACTION,
                'outcome_requested' => $outcome,
                'reason' => 'explicit_confirmation_missing',
            ]);
            $this->persistExecution($task, $execution);
            return $this->formatResponse($task->fresh(), $execution);
        }

        $execution['confirmed_at'] = now()->toIso8601String();
        $execution['explicit_user_confirmation'] = true;

        if ($outcome === 'submitted') {
            // "Record submission confirmation only when actual evidence exists."
            if ($evidence === '') {
                $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
                $execution['errors'][] = 'Submission cannot be confirmed without evidence. Provide confirmation details (e.g. confirmation message, reference, or notes).';
                $execution['confirmation_evidence'] = null;
                $execution['evidence_record'] = null;
                $this->appendAuditEvent($execution, 'awaiting_user_action', $user, [
                    'status' => self::STATUS_AWAITING_USER_ACTION,
                    'outcome_requested' => 'submitted',
                    'reason' => 'evidence_missing',
                    'evidence_provided' => false,
                ]);
            } else {
                $execution['execution_status'] = self::STATUS_SUBMITTED_CONFIRMED;
                $execution['confirmation_evidence'] = mb_substr($evidence, 0, 4000);
                $execution['manual_actions_required'] = array_values(array_filter(
                    $execution['manual_actions_required'] ?? [],
                    fn ($s) => ! is_string($s) || stripos($s, 'submit') === false
                ));
                // Evidence is user-provided only; never claim independent verification.
                $execution['evidence_record'] = [
                    'type' => $evidenceType !== '' ? $evidenceType : 'user_reported_note',
                    'description' => mb_substr($evidence, 0, 4000),
                    'confirmed_at' => $execution['confirmed_at'],
                    'confirmed_by_user_id' => $user->id,
                    'confirmed_by' => (string) ($user->name ?? $user->email ?? 'user'),
                    'verification' => 'user_reported_unverified',
                ];
                $this->appendAuditEvent($execution, 'submitted_confirmed', $user, [
                    'status' => self::STATUS_SUBMITTED_CONFIRMED,
                    'evidence_type' => $execution['evidence_record']['type'],
                    'evidence_provided' => true,
                    'verification' => 'user_reported_unverified',
                ]);
            }
        } elseif ($outcome === 'failed') {
            $execution['execution_status'] = self::STATUS_FAILED;
            $execution['confirmation_evidence'] = $evidence !== '' ? mb_substr($evidence, 0, 4000) : null;
            $errorMsg = isset($payload['error']) && is_string($payload['error'])
                ? mb_substr($payload['error'], 0, 1000)
                : 'User reported execution failure.';
            $execution['errors'][] = $errorMsg;
            if ($evidence !== '') {
                $execution['evidence_record'] = [
                    'type' => $evidenceType !== '' ? $evidenceType : 'user_reported_note',
                    'description' => mb_substr($evidence, 0, 4000),
                    'confirmed_at' => $execution['confirmed_at'],
                    'confirmed_by_user_id' => $user->id,
                    'confirmed_by' => (string) ($user->name ?? $user->email ?? 'user'),
                    'verification' => 'user_reported_unverified',
                ];
            }
            $this->appendAuditEvent($execution, 'failed', $user, [
                'status' => self::STATUS_FAILED,
                'error' => $errorMsg,
                'evidence_provided' => $evidence !== '',
                'verification' => $evidence !== '' ? 'user_reported_unverified' : null,
            ]);
        } elseif ($outcome === 'awaiting_user_action') {
            $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            $execution['confirmation_evidence'] = $evidence !== '' ? mb_substr($evidence, 0, 4000) : null;
            $this->appendAuditEvent($execution, 'awaiting_user_action', $user, [
                'status' => self::STATUS_AWAITING_USER_ACTION,
                'evidence_provided' => $evidence !== '',
            ]);
        } else {
            // Unknown/other outcomes stay safe.
            $execution['execution_status'] = self::STATUS_UNKNOWN;
            $execution['confirmation_evidence'] = $evidence !== '' ? mb_substr($evidence, 0, 4000) : null;
            $this->appendAuditEvent($execution, 'unknown', $user, [
                'status' => self::STATUS_UNKNOWN,
                'evidence_provided' => $evidence !== '',
            ]);
        }

        $execution['timestamps']['last_confirmed_at'] = $execution['confirmed_at'];
        $this->persistExecution($task, $execution);

        // Never auto-mark Application as submitted. Caller/user must use existing
        // status update flow with explicit intent.

        return $this->formatResponse($task->fresh(), $execution);
    }

    /**
     * Build deterministic proposed mapping from existing records only.
     * Values are suggestions; user must review/edit. No fabricated answers.
     *
     * @return array<string,array<string,mixed>>
     */
    private function buildMapping(User $user, Application $application, ?JobListing $job): array
    {
        $user->loadMissing(['profile', 'resumes']);
        $profile = $user->profile;

        $fullName = (string) ($user->name ?? '');
        $email = (string) ($user->email ?? '');
        $phone = (string) ($profile->phone ?? '');
        $location = (string) ($profile->location ?? $profile->country ?? '');
        $summary = (string) ($profile->summary ?? '');
        $skills = is_array($profile->skills ?? null) ? implode(', ', $profile->skills) : '';
        $coverLetter = (string) ($application->cover_letter ?? '');
        $resumeName = (string) ($application->resume?->original_name ?? $user->resumes->first()?->original_name ?? '');

        $suggest = function (string $value, string $source, string $confidence = 'suggested'): array {
            $v = trim($value);
            return [
                'proposed_value' => $v !== '' ? $v : null,
                'source' => $source,
                'confidence' => $v !== '' ? $confidence : 'missing',
                'editable' => true,
                'note' => $v !== '' ? 'Review before use; do not submit without checking.' : 'No existing data found. Fill manually if required.',
            ];
        };

        return [
            'full_name' => $suggest($fullName, 'user.name', 'confirmed'),
            'email' => $suggest($email, 'user.email', 'confirmed'),
            'phone' => $suggest($phone, 'profile.phone'),
            'location' => $suggest($location, 'profile.location/country'),
            'resume' => $suggest($resumeName, 'application.resume/profile', $resumeName ? 'suggested' : 'missing'),
            'cover_letter' => $suggest($coverLetter, 'application.cover_letter/preparation'),
            'summary' => $suggest($summary, 'profile.summary'),
            'skills' => $suggest($skills, 'profile.skills'),
            'linkedin_or_portfolio' => $suggest('', 'not_available', 'missing'),
            'work_authorization' => [
                'proposed_value' => null,
                'source' => 'sensitive_manual',
                'confidence' => 'manual_required',
                'editable' => true,
                'note' => 'Sensitive/eligibility question. Answer manually; ApplyMate will not fabricate this.',
            ],
            'sponsorship' => [
                'proposed_value' => null,
                'source' => 'sensitive_manual',
                'confidence' => 'manual_required',
                'editable' => true,
                'note' => 'Sensitive question. Answer manually based on your actual situation.',
            ],
            'job_title_target' => $suggest((string) ($job->title ?? ''), 'job_listing.title', 'confirmed'),
            'company_target' => $suggest((string) ($job->company_name ?? ''), 'job_listing.company_name', 'confirmed'),
        ];
    }

    /**
     * @param array<string,mixed> $mapping
     * @return array<string,mixed>
     */
    private function sanitizeMapping(array $mapping): array
    {
        $clean = [];
        foreach ($mapping as $key => $value) {
            if (! is_string($key)) {
                continue;
            }
            $k = mb_substr($key, 0, 80);
            if (is_array($value)) {
                $pv = $value['proposed_value'] ?? null;
                $clean[$k] = [
                    'proposed_value' => is_string($pv) ? mb_substr($pv, 0, 5000) : ($pv === null ? null : mb_substr((string) $pv, 0, 5000)),
                    'source' => is_string($value['source'] ?? null) ? mb_substr($value['source'], 0, 120) : 'user_edited',
                    'confidence' => is_string($value['confidence'] ?? null) ? mb_substr($value['confidence'], 0, 40) : 'user_edited',
                    'editable' => true,
                    'note' => is_string($value['note'] ?? null) ? mb_substr($value['note'], 0, 300) : null,
                ];
            } elseif (is_string($value) || is_numeric($value) || $value === null) {
                $clean[$k] = [
                    'proposed_value' => $value === null ? null : mb_substr((string) $value, 0, 5000),
                    'source' => 'user_edited',
                    'confidence' => 'user_edited',
                    'editable' => true,
                    'note' => 'User-edited value. Review before use.',
                ];
            }
        }
        return $clean;
    }

    private function resolveApplyUrl(Application $application, ?JobListing $job): ?string
    {
        $candidates = [
            $application->external_application_url,
            $job?->source_url,
        ];
        foreach ($candidates as $url) {
            if (is_string($url) && $url !== '' && UrlSafety::isSafe($url)) {
                return $url;
            }
        }
        return null;
    }

    /**
     * @return array<string,mixed>
     */
    private function baseExecutionState(Application $application, ?JobListing $job, ?string $applyUrl): array
    {
        return [
            'application_id' => $application->id,
            'job_id' => $job?->id,
            'apply_url' => $applyUrl,
            'execution_status' => self::STATUS_UNKNOWN,
            'supported_steps' => [],
            'manual_actions_required' => [],
            'errors' => [],
            'warnings' => [],
            'field_mapping' => [],
            'reviewed' => false,
            'reviewed_at' => null,
            'explicit_user_confirmation' => false,
            'confirmation_evidence' => null,
            'confirmed_at' => null,
            'form_analysis' => null,
            'evidence_record' => null,
            // Append-only audit trail of execution lifecycle events.
            'audit_history' => [],
            'timestamps' => [
                'prepared_at' => now()->toIso8601String(),
            ],
            'disclaimer' => 'Guided assistance only. ApplyMate never submits applications automatically, never bypasses CAPTCHA/Cloudflare/login/anti-bot protections, and never fabricates answers. You must review and explicitly confirm every action. Evidence is user-provided and not independently verified.',
        ];
    }

    private function latestTask(User $user, Application $application): ?BrowserTask
    {
        $tasks = BrowserTask::where('user_id', $user->id)
            ->where('task_type', 'execution_assist')
            ->latest()
            ->limit(50)
            ->get();

        foreach ($tasks as $task) {
            $result = is_array($task->result) ? $task->result : [];
            $appId = $result['application_id'] ?? ($result['execution']['application_id'] ?? null);
            if ((int) $appId === (int) $application->id) {
                return $task;
            }
        }
        return null;
    }

    private function requireTask(User $user, Application $application): BrowserTask
    {
        $task = $this->latestTask($user, $application);
        if (! $task) {
            abort(404, 'Execution assistance has not been prepared for this application.');
        }
        return $task;
    }

    /**
     * Merge worker form analysis back into execution state and derive status.
     *
     * @return array<string,mixed>
     */
    private function syncExecutionFromTask(BrowserTask $task, ?User $actor = null): array
    {
        $result = is_array($task->result) ? $task->result : [];
        $execution = is_array($result['execution'] ?? null) ? $result['execution'] : $this->baseExecutionStateFromResult($result);

        // Ensure append-only history/evidence structures exist for legacy states.
        if (! is_array($execution['audit_history'] ?? null)) {
            $execution['audit_history'] = [];
        }
        if (! array_key_exists('evidence_record', $execution)) {
            $execution['evidence_record'] = null;
        }

        // Incorporate latest worker analysis (read-only) if present.
        $analysis = $result['analysis'] ?? null;
        $analysisEventAppended = false;
        if (is_array($analysis)) {
            $execution['form_analysis'] = [
                'supported' => (bool) ($analysis['supported'] ?? false),
                'blockers' => array_values(array_filter($analysis['blockers'] ?? [], 'is_string')),
                'fields' => is_array($analysis['fields'] ?? null) ? $analysis['fields'] : [],
                'manual_steps' => is_array($analysis['manual_steps'] ?? null) ? $analysis['manual_steps'] : [],
            ];
            // Append "analyzed" event once per analysis result (idempotent).
            $marker = (string) ($execution['timestamps']['analysis_finished_at'] ?? optional($task->finished_at)->toIso8601String() ?? '');
            $prevMarker = (string) ($execution['timestamps']['analysis_event_marker'] ?? '');
            if ($marker !== '' && $marker !== $prevMarker && ! $this->hasAuditEvent($execution, 'analyzed', $marker)) {
                $this->appendAuditEvent($execution, 'analyzed', $actor, [
                    'status' => $execution['execution_status'] ?? null,
                    'supported' => $execution['form_analysis']['supported'],
                    'blockers' => $execution['form_analysis']['blockers'],
                    'field_count' => count($execution['form_analysis']['fields']),
                    'marker' => $marker,
                    'actor_type' => $actor ? 'user' : 'system',
                ], $marker);
                $execution['timestamps']['analysis_event_marker'] = $marker;
                $analysisEventAppended = true;
            }

            $blockers = $execution['form_analysis']['blockers'];
            if (! empty($blockers)) {
                $execution['manual_actions_required'] = array_values(array_unique(array_merge(
                    $execution['manual_actions_required'] ?? [],
                    ['Manual action required due to: ' . implode(', ', $blockers)]
                )));
                if (($execution['execution_status'] ?? '') !== self::STATUS_SUBMITTED_CONFIRMED) {
                    $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
                }
            } elseif (($execution['form_analysis']['supported'] ?? false) === true
                && in_array($execution['execution_status'] ?? '', [self::STATUS_UNKNOWN, self::STATUS_PREPARED], true)) {
                $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            }
        }

        // Reflect task failure unless already confirmed with evidence.
        if ($task->status === 'failed' && ($execution['execution_status'] ?? '') !== self::STATUS_SUBMITTED_CONFIRMED) {
            $execution['warnings'][] = 'Form analysis task failed or worker unavailable; proceed manually with caution.';
            $failMarker = (string) (optional($task->finished_at)->toIso8601String() ?? $task->updated_at?->toIso8601String() ?? '');
            if ($failMarker !== '' && ! $this->hasAuditEvent($execution, 'failed', $failMarker)) {
                $this->appendAuditEvent($execution, 'failed', $actor, [
                    'status' => $execution['execution_status'] ?? null,
                    'reason' => $task->error ?: 'worker_failure',
                    'marker' => $failMarker,
                    'actor_type' => $actor ? 'user' : 'system',
                ], $failMarker);
            }
            if (empty($execution['form_analysis'])) {
                $execution['execution_status'] = self::STATUS_AWAITING_USER_ACTION;
            }
        }

        if ($task->status === 'running' || $task->status === 'queued') {
            $execution['warnings'][] = 'Form analysis is still in progress.';
        }

        $execution['timestamps']['task_updated_at'] = optional($task->updated_at)->toIso8601String();
        $execution['timestamps']['task_finished_at'] = optional($task->finished_at)->toIso8601String();
        $execution['task_status'] = $task->status;

        // Normalize status to known set.
        $allowed = [self::STATUS_PREPARED, self::STATUS_AWAITING_USER_ACTION, self::STATUS_SUBMITTED_CONFIRMED, self::STATUS_FAILED, self::STATUS_UNKNOWN];
        if (! in_array($execution['execution_status'] ?? null, $allowed, true)) {
            $execution['execution_status'] = self::STATUS_UNKNOWN;
        }

        return $execution;
    }

    /**
     * @param array<string,mixed> $result
     * @return array<string,mixed>
     */
    private function baseExecutionStateFromResult(array $result): array
    {
        return [
            'application_id' => $result['application_id'] ?? null,
            'job_id' => $result['job_id'] ?? null,
            'apply_url' => $result['url'] ?? null,
            'execution_status' => self::STATUS_UNKNOWN,
            'supported_steps' => [],
            'manual_actions_required' => [],
            'errors' => [],
            'warnings' => [],
            'field_mapping' => [],
            'reviewed' => false,
            'form_analysis' => null,
            'evidence_record' => null,
            'audit_history' => [],
            'timestamps' => [],
            'disclaimer' => 'Guided assistance only. ApplyMate never submits applications automatically. Evidence is user-provided and not independently verified.',
        ];
    }

    /**
     * Append an audit event to execution history. Append-only: never rewrites or
     * removes existing events. Sensitive data must not be recorded.
     *
     * @param array<string,mixed> $execution
     * @param array<string,mixed> $details
     */
    private function appendAuditEvent(array &$execution, string $event, ?User $actor, array $details = [], ?string $dedupeKey = null): void
    {
        if (! is_array($execution['audit_history'] ?? null)) {
            $execution['audit_history'] = [];
        }
        $at = now()->toIso8601String();
        $execution['audit_history'][] = [
            'event' => $event,
            'at' => $at,
            'actor_id' => $actor?->id,
            'actor' => $actor ? (string) ($actor->name ?? $actor->email ?? 'user') : 'system',
            'actor_type' => $actor ? 'user' : 'system',
            'details' => $details,
            'dedupe_key' => $dedupeKey,
        ];
    }

    /**
     * Check if an audit event (optionally by marker) already exists. Used to keep
     * derived/system events idempotent without rewriting history.
     *
     * @param array<string,mixed> $execution
     */
    private function hasAuditEvent(array $execution, string $event, ?string $marker = null): bool
    {
        foreach (($execution['audit_history'] ?? []) as $e) {
            if (! is_array($e) || ($e['event'] ?? null) !== $event) {
                continue;
            }
            if ($marker === null) {
                return true;
            }
            $ek = $e['dedupe_key'] ?? ($e['details']['marker'] ?? null);
            if ((string) $ek === $marker) {
                return true;
            }
        }
        return false;
    }

    /**
     * @param array<string,mixed> $execution
     */
    private function persistExecution(BrowserTask $task, array $execution): void
    {
        $result = is_array($task->result) ? $task->result : [];
        $result['execution'] = $execution;
        $result['application_id'] = $execution['application_id'] ?? ($result['application_id'] ?? null);
        $result['job_id'] = $execution['job_id'] ?? ($result['job_id'] ?? null);
        $task->update(['result' => $result]);
    }

    /**
     * @param array<string,mixed> $execution
     * @return array<string,mixed>
     */
    private function formatResponse(?BrowserTask $task, array $execution): array
    {
        $out = ['execution' => $execution];
        if ($task) {
            $out['task'] = [
                'id' => $task->id,
                'status' => $task->status,
                'task_type' => $task->task_type,
                'url' => $task->url,
                'error' => $task->error,
                'error_category' => $task->error_category,
                'finished_at' => optional($task->finished_at)->toIso8601String(),
            ];
        }
        return $out;
    }

    /**
     * @param array<string,mixed> $execution
     */
    private function storeExecutionTask(User $user, Application $application, ?JobListing $job, ?string $applyUrl, array $execution, string $status): BrowserTask
    {
        return BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'execution_assist',
            'url' => $applyUrl ?? ($job?->source_url ?? ''),
            'status' => $status,
            'queued_at' => now(),
            'finished_at' => now(),
            'error' => $status === 'failed' ? ($execution['errors'][0] ?? 'Execution assistance unavailable.') : null,
            'result' => [
                'execution' => $execution,
                'application_id' => $application->id,
                'job_id' => $job?->id,
            ],
        ]);
    }
}