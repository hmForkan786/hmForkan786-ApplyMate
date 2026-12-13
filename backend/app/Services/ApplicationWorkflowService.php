<?php

namespace App\Services;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\FollowUpDraft;
use App\Models\InterviewPreparation;
use App\Models\JobListing;
use App\Models\ResumeAnalysis;
use App\Models\User;

/**
 * Unified, guided application workflow summary.
 *
 * Connects existing ApplyMate modules (discovery, matching/eligibility, readiness,
 * resume analysis, preparation, document export, tracking, interview prep, follow-up)
 * into a single deterministic state. No automatic submission/email; manual approval
 * is always required for external application.
 */
class ApplicationWorkflowService
{
    public function __construct(
        private JobMatchingService $matcher,
        private ApplicationReadinessService $readiness,
    ) {}

    /**
     * @return array<string,mixed>
     */
    public function summarize(User $user, JobListing $job, ?Application $application = null): array
    {
        $user->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $job->loadMissing('source');
        $profile = $user->profile;

        $application = $application ?: Application::where('user_id', $user->id)
            ->where('job_listing_id', $job->id)
            ->first();

        $hasApplication = $application !== null;
        $match = $this->matcher->score($job, $user, $profile);
        $readinessResult = $this->readiness->assess($user, $job, $application);

        $latestAnalysis = ResumeAnalysis::where('user_id', $user->id)->latest()->first();
        $hasResumeAnalysis = $latestAnalysis !== null;
        $hasResume = $user->resumes()->exists() || ($application?->resume !== null);

        $prep = $application
            ? ApplicationPreparation::where('application_id', $application->id)->first()
            : null;
        $prepContent = is_array($prep?->content) ? $prep->content : [];

        // Checklist progress is stored in the same table but is not generated
        // application preparation. Only generated preparation material counts.
        $hasPreparation = $prep !== null && (
            isset($prepContent['summary'])
            || isset($prepContent['skills_to_highlight'])
            || isset($prepContent['experience_bullets'])
            || trim((string) ($prepContent['cover_letter'] ?? '')) !== ''
            || isset($prepContent['screening_answers'])
            || isset($prepContent['notes'])
            || isset($prepContent['missing_info'])
        );
        $hasCoverLetterDraft = trim((string) ($application?->cover_letter ?? '')) !== ''
            || trim((string) ($prepContent['cover_letter'] ?? '')) !== '';

        // Interview prep and follow-up are stored in their own tables (not in
        // preparation content). Check those for accurate completion detection.
        $interviewPrepRecord = $application
            ? InterviewPreparation::where('application_id', $application->id)->first()
            : null;
        $followUpRecord = $application
            ? FollowUpDraft::where('application_id', $application->id)->first()
            : null;
        $hasInterviewPrep = $interviewPrepRecord !== null;
        $hasFollowUp = $followUpRecord !== null;

        // Export endpoints can use a generated preparation, an explicit cover
        // letter, or an available resume/profile; a checklist-only record is not
        // itself an exportable generated document.
        $hasResumeExport = $hasPreparation
            || $hasCoverLetterDraft
            || $application?->resume !== null
            || $user->resumes()->exists();

        $applicationStatus = $application?->status ?? 'not_tracked';
        $isApplied = $applicationStatus === 'applied' || $application?->applied_date !== null;
        $isTracked = $hasApplication;

        // Determine completed steps with status + action metadata.
        $steps = [];
        $step = function (string $key, string $label, bool $completed, bool $optional, ?string $status, ?string $action, ?string $reason) use (&$steps): void {
            $steps[] = [
                'key' => $key,
                'label' => $label,
                'completed' => $completed,
                'optional' => $optional,
                'status' => $status ?? ($completed ? 'completed' : ($optional ? 'optional' : 'pending')),
                'action' => $action,
                'reason' => $reason,
            ];
        };

        $step('job_discovered', 'Job discovered', true, false, 'completed', null, 'Job listing is available in ApplyMate.');
        $step('match_assessed', 'Job matching & eligibility assessed', true, false, 'completed', null, 'Deterministic match score and eligibility assessment computed.');
        $step('readiness_checked', 'Application readiness checked', true, false, 'completed', null, 'Readiness status: ' . $readinessResult['readiness_status'] . '.');
        $step('resume_available', 'Resume available', $hasResume, false, null, $hasResume ? null : '/profile', $hasResume ? 'A resume is on file.' : 'Upload a resume to continue.');
        $step('resume_analyzed', 'Resume analyzed', $hasResumeAnalysis, false, null, $hasResumeAnalysis ? null : '/profile', $hasResumeAnalysis ? 'Latest resume analysis found.' : 'Run resume analysis to improve matching.');
        $step('application_created', 'Application tracked in ApplyMate', $isTracked, false, null, $isTracked ? null : 'track', $isTracked ? 'Application record exists.' : 'Use "Track in ApplyMate" to create an application record.');
        $step('readiness_complete', 'Application readiness complete', $readinessResult['readiness_status'] === 'ready' || $readinessResult['readiness_status'] === 'ready_with_warnings', false, null, null, 'Readiness: ' . $readinessResult['readiness_status'] . '.');
        $step('preparation_done', 'Tailored application prepared', $hasPreparation, false, null, $hasPreparation ? null : 'prepare', $hasPreparation ? 'Application preparation record exists.' : 'Generate AI preparation (draft) to tailor materials.');
        $step('cover_letter_ready', 'Cover letter prepared', $hasCoverLetterDraft, false, null, null, $hasCoverLetterDraft ? 'Cover letter text is available.' : 'Prepare a cover letter before applying.');
        $step('documents_exported', 'Documents exportable', $hasResumeExport, false, null, $hasResumeExport ? 'export' : null, $hasResumeExport ? 'Resume/cover-letter export endpoints available.' : 'Generate preparation to enable exports.');
        $step('reviewed', 'User review & confirmation', $applicationStatus === 'ready' || $applicationStatus === 'applied' || $isApplied, false, null, null, 'Manual review required before external application.');
        $step('applied_externally', 'Manual external application', $isApplied, false, null, $isApplied ? null : 'external_apply', $isApplied ? 'Marked as applied (manual).' : 'Apply on the external site manually, then mark as applied.');
        $step('interview_prep', 'Interview preparation', $hasInterviewPrep, true, null, $hasInterviewPrep ? null : 'interview_prep', $hasInterviewPrep ? 'Interview prep available.' : 'Optional: generate interview prep.');
        $step('follow_up', 'Follow-up assistance', $hasFollowUp, true, null, $hasFollowUp ? null : 'follow_up', $hasFollowUp ? 'Follow-up draft available.' : 'Optional: generate follow-up draft.');

        $completedCount = count(array_filter($steps, fn ($s) => $s['completed']));
        $totalCount = count($steps);

        // Current stage: first incomplete step (or last if all complete).
        $currentStage = null;
        foreach ($steps as $s) {
            if (! $s['completed']) {
                $currentStage = $s['key'];
                break;
            }
        }
        if ($currentStage === null) {
            $currentStage = 'complete';
        }

        $pendingActions = array_values(array_filter($steps, fn ($s) => ! $s['completed']));

        return [
            'job_id' => $job->id,
            'application_id' => $application?->id,
            'application_status' => $applicationStatus,
            'current_stage' => $currentStage,
            'completed_count' => $completedCount,
            'total_count' => $totalCount,
            'readiness_status' => $readinessResult['readiness_status'],
            'readiness_label' => $readinessResult['readiness_label'],
            'match_score' => $match['score'] ?? 0,
            'eligibility' => $match['eligibility'] ?? null,
            'steps' => $steps,
            'pending_actions' => $pendingActions,
            'prepared_documents' => [
                'cover_letter' => $hasCoverLetterDraft,
                'resume_export' => $hasResumeExport,
                'interview_prep' => $hasInterviewPrep,
                'follow_up' => $hasFollowUp,
            ],
            'manual_approval_required' => true,
            'disclaimer' => 'Workflow progress is derived from existing records. External application is always manual; ApplyMate never submits applications automatically.',
        ];
    }
}
