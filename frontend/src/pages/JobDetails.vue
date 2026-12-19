<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import { getJobDetail, listSavedJobs, saveJob, unsaveJob, getApplicationReadiness, updateReadinessProgress, getApplicationWorkflow } from '@/services/job';
import type { WorkflowSummary } from '@/types/job';
import {
    createEligibilityEvidence,
    getLatestEligibilityEvidence,
} from '@/services/eligibility';
import {
    listApplications,
    createApplication,
    updateApplication,
    updateApplicationStatus,
    exportApplicationDocument,
    fetchPreparation,
    prepareApplication,
    savePreparation,
    getExecution,
    reviewExecution,
    confirmExecution,
    getApplication,
    fetchInterviewPrep,
    generateInterviewPrep,
    saveInterviewPrep,
    fetchFollowUp,
    generateFollowUp,
    saveFollowUp,
} from '@/services/application';
import { fetchAnalysisHistory, listResumes } from '@/services/profile';
import type { Job, JobDetailResponse, ReadinessAssessment } from '@/types/job';
import type { Resume } from '@/types/profile';
import type { StoredEligibilityAssessment } from '@/types/eligibility';
import type { Application, ExecutionState } from '@/types/application';
import { safeExternalUrl } from '@/utils/url';

const route = useRoute();
const router = useRouter();

const loading = ref(true);
const error = ref('');
const notFound = ref(false);
const unauthorized = ref(false);
const detail = ref<JobDetailResponse | null>(null);
const saved = ref(false);
const saving = ref(false);
const saveError = ref('');

const application = ref<Application | null>(null);
const applicationLoading = ref(false);
const tracking = ref(false);
const trackError = ref('');
const timelineError = ref('');
const statusUpdating = ref(false);
const statusError = ref('');
const selectedStatus = ref<Application['status']>('draft');

const notesSaving = ref(false);
const notesError = ref('');
const notesSuccess = ref('');
const notesFieldErrors = ref<Record<string, string>>({});

const resumeSaving = ref(false);
const resumeError = ref('');
const resumeSuccess = ref('');
const selectedResumeId = ref<number | null>(null);
const exportingDocument = ref('');
const exportError = ref('');
const notesForm = ref({
    notes: '',
    cover_letter: '',
    resume_id: null as number | null,
    follow_up_date: '',
    interview_date: '',
    interview_notes: '',
    source: '',
    external_application_url: '',
});

const preparation = ref<any>(null);
const preparationLoading = ref(false);
const preparing = ref(false);
const preparationError = ref('');
const prepSaving = ref(false);
const prepSaveError = ref('');
const prepSaveSuccess = ref('');
const prepContent = ref<Record<string, any>>({});
const prepNotes = ref('');

const followUpDraft = ref<any>(null);
const followUpLoading = ref(false);
const followUpGenerating = ref(false);
const followUpSaving = ref(false);
const followUpError = ref('');
const followUpSuccess = ref('');
const followUpSubject = ref('');
const followUpBody = ref('');

const interviewPrep = ref<any>(null);
const interviewPrepLoading = ref(false);
const interviewPrepGenerating = ref(false);
const interviewPrepSaving = ref(false);
const interviewPrepError = ref('');
const interviewPrepSuccess = ref('');
const interviewPrepNotes = ref('');
const interviewPrepContent = ref<Record<string, any>>({});

const readiness = ref<ReadinessAssessment | null>(null);
const readinessLoading = ref(false);
const readinessError = ref('');
const readinessUpdating = ref(false);

const execution = ref<ExecutionState | null>(null);
const executionLoading = ref(false);
const executionError = ref('');
const executionReviewNotes = ref('');
const executionReviewing = ref(false);
const executionConfirming = ref(false);
const executionConfirmError = ref('');
const executionConfirmOutcome = ref<'awaiting_user_action' | 'failed' | 'submitted'>('awaiting_user_action');
const executionEvidence = ref('');
const executionEvidenceType = ref('user_reported_note');

const workflow = ref<WorkflowSummary | null>(null);
const workflowLoading = ref(false);
const workflowError = ref('');

const applicationStatuses: Application['status'][] = [
    'draft', 'saved', 'ready', 'applied', 'assessment',
    'interview', 'offer', 'rejected', 'withdrawn',
];

function syncNotesForm(app: Application | null): void {
    notesForm.value = {
        notes: app?.notes ?? '',
        cover_letter: app?.cover_letter ?? '',
        resume_id: app?.resume_id ?? null,
        follow_up_date: app?.follow_up_date ?? '',
        interview_date: app?.interview_date ? new Date(app.interview_date).toISOString().slice(0, 16) : '',
        interview_notes: app?.interview_notes ?? '',
        source: app?.source ?? '',
        external_application_url: app?.external_application_url ?? '',
    };
    notesFieldErrors.value = {};
    notesSuccess.value = '';
}

const evidence = ref<StoredEligibilityAssessment | null>(null);
const evidenceLoading = ref(false);
const evidenceError = ref('');
const evidencePresence = ref<'unknown' | 'present' | 'absent' | 'error'>('unknown');

const resumes = ref<Resume[]>([]);
const resumesLoading = ref(false);
const resumesLoadError = ref('');
const analyzedResumeIds = ref<Set<number>>(new Set());
const evidenceResumeId = ref<number | null>(null);
const creatingEvidence = ref(false);
const createEvidenceError = ref('');

const analyzedResumes = computed<Resume[]>(() =>
    resumes.value.filter((resume) => analyzedResumeIds.value.has(resume.id)),
);

const job = computed<Job | null>(() => detail!.value?.job ?? null);

const sortedStatusHistory = computed(() => {
    const history = application.value?.status_histories ?? [];
    return [...history].sort((a, b) => {
        const timeA = new Date(a.created_at ?? 0).getTime();
        const timeB = new Date(b.created_at ?? 0).getTime();
        if (timeA !== timeB) return timeA - timeB;
        return a.id - b.id;
    });
});

function requestStatus(e: unknown): number | undefined {
    return (e as { response?: { status?: number } })?.response?.status;
}

function errorMessage(e: unknown, fallback: string): string {
    const message = (e as { response?: { data?: { message?: string } } })?.response?.data?.message;
    return message || fallback;
}

function formatDate(value: string | null | undefined): string {
    if (!value) return 'Not provided';
    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleDateString();
}

function formatDateTime(value: string | null | undefined): string {
    if (!value) return 'Not provided';
    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString();
}

function salaryLabel(job: Job): string {
    if (job.salary_min === null && job.salary_max === null) return 'Not specified';
    const currency = job.salary_currency ?? '';
    const min = job.salary_min !== null ? `${currency}${job.salary_min.toLocaleString()}` : '';
    const max = job.salary_max !== null ? `${currency}${job.salary_max.toLocaleString()}` : '';
    const range = min && max ? `${min}–${max}` : min || max;
    return `${range}${job.salary_period ? ` / ${job.salary_period}` : ''}`;
}

function remoteLabel(value: Job['remote_type']): string {
    if (value === 'remote') return 'Remote';
    if (value === 'hybrid') return 'Hybrid';
    if (value === 'on_site') return 'On-site';
    return 'Not provided';
}

function sponsorshipLabel(value: string): string {
    if (value === 'supported') return 'Sponsorship supported';
    if (value === 'unavailable') return 'Sponsorship unavailable';
    return 'Sponsorship unknown';
}

async function loadJob(id: number): Promise<void> {
    loading.value = true;
    applicationLoading.value = true;
    error.value = '';
    notFound.value = false;
    unauthorized.value = false;
    detail!.value = null;
    application.value = null;
    preparation.value = null;
    readiness.value = null;
    execution.value = null;
    workflow.value = null;
    followUpDraft.value = null;
    interviewPrep.value = null;
    evidence.value = null;
    evidencePresence.value = 'unknown';
    evidenceError.value = '';

    try {
        const [jobDetail, savedJobs, applications] = await Promise.all([
            getJobDetail(id),
            listSavedJobs(),
            listApplications({ per_page: 50 }),
        ]);
        detail!.value = jobDetail;
        saved.value = savedJobs.some((item) => item.id === id);
        const foundApplication = applications.data.find((item) => item.job_listing_id === id) ?? null;
        if (foundApplication) {
            try {
                application.value = await getApplication(foundApplication.id);
            } catch {
                application.value = foundApplication;
            }
        } else {
            application.value = null;
        }
        selectedStatus.value = application.value?.status ?? 'draft';
        selectedResumeId.value = application.value?.resume_id ?? null;
        syncNotesForm(application.value);
        timelineError.value = '';
        if (application.value) {
            void loadPreparation(application.value.id);
            void loadReadiness(application.value.id);
            void loadExecution(application.value.id);
            void loadWorkflow(application.value.id);
            void loadFollowUp(application.value.id);
            void loadInterviewPrep(application.value.id);
        } else {
            preparation.value = null;
            readiness.value = null;
            execution.value = null;
            workflow.value = null;
            followUpDraft.value = null;
            interviewPrep.value = null;
        }
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status === 404) {
            notFound.value = true;
        } else if (status === 401 || status === 403) {
            unauthorized.value = true;
        } else {
            error.value = errorMessage(e, 'Failed to load this job. Please try again.');
        }
    } finally {
        loading.value = false;
        applicationLoading.value = false;
    }
}

async function toggleSave(): Promise<void> {
    if (!job.value || saving.value) return;
    saving.value = true;
    saveError.value = '';
    try {
        if (saved.value) {
            await unsaveJob(job.value.id);
            saved.value = false;
        } else {
            await saveJob(job.value.id);
            saved.value = true;
        }
    } catch (e: unknown) {
        saveError.value = errorMessage(e, 'Failed to update the bookmark.');
    } finally {
        saving.value = false;
    }
}

async function trackApplication(): Promise<void> {
    if (!job.value || tracking.value || application.value) return;
    if (!window.confirm('Track this job as an application? This only creates an internal tracking record and does not submit anything to the employer.')) {
        return;
    }
    tracking.value = true;
    trackError.value = '';
    try {
        const created = await createApplication({ job_listing_id: job.value.id });
        try {
            application.value = await getApplication(created.id);
        } catch {
            application.value = created;
        }
        selectedStatus.value = application.value.status;
        selectedResumeId.value = application.value.resume_id ?? null;
        syncNotesForm(application.value);
        void loadWorkflow(application.value.id);
    } catch (e: unknown) {
        const status = requestStatus(e);
        const existing = (e as { response?: { data?: { application?: Application } } })?.response?.data?.application;
        if (status === 409 && existing) {
            try {
                application.value = await getApplication(existing.id);
            } catch {
                application.value = existing;
            }
            selectedStatus.value = application.value.status;
            selectedResumeId.value = application.value.resume_id ?? null;
            syncNotesForm(application.value);
            void loadWorkflow(application.value.id);
        } else if (status === 409) {
            try {
                const refreshed = await listApplications({ per_page: 50 });
                const found = refreshed.data.find((item) => item.job_listing_id === job.value?.id) ?? null;
                if (found) {
                    try {
                        application.value = await getApplication(found.id);
                    } catch {
                        application.value = found;
                    }
                } else {
                    application.value = null;
                }
                selectedStatus.value = application.value?.status ?? selectedStatus.value;
                selectedResumeId.value = application.value?.resume_id ?? null;
                syncNotesForm(application.value);
                if (application.value) void loadWorkflow(application.value.id);
            } catch {
                trackError.value = errorMessage(e, 'This job is already tracked, but its application details could not be refreshed.');
            }
        } else {
            trackError.value = errorMessage(e, 'Failed to track this application.');
        }
    } finally {
        tracking.value = false;
    }
}

async function updateStatus(): Promise<void> {
    if (!application.value || statusUpdating.value) return;
    if (selectedStatus.value === application.value.status) return;
    if (!window.confirm(`Change application status to "${selectedStatus.value}"? This only updates your internal tracking record.`)) {
        selectedStatus.value = application.value.status;
        return;
    }
    statusUpdating.value = true;
    statusError.value = '';
    try {
        const updated = await updateApplicationStatus(application.value.id, selectedStatus.value);
        application.value = updated;
        selectedStatus.value = updated.status;
        void loadWorkflow(updated.id);
    } catch (e: unknown) {
        statusError.value = errorMessage(e, 'Failed to update application status.');
        selectedStatus.value = application.value.status;
    } finally {
        statusUpdating.value = false;
    }
}

async function saveNotesAndMaterials(): Promise<void> {
    if (!application.value || notesSaving.value) return;
    notesSaving.value = true;
    notesError.value = '';
    notesSuccess.value = '';
    notesFieldErrors.value = {};
    try {
        const updated = await updateApplication(application.value.id, {
            notes: notesForm.value.notes,
            cover_letter: notesForm.value.cover_letter || null,
            resume_id: notesForm.value.resume_id,
            follow_up_date: notesForm.value.follow_up_date || null,
            interview_date: notesForm.value.interview_date || null,
            interview_notes: notesForm.value.interview_notes || null,
            source: notesForm.value.source || null,
            external_application_url: notesForm.value.external_application_url || null,
        });
        application.value = updated;
        selectedStatus.value = updated.status;
        syncNotesForm(updated);
        void loadWorkflow(updated.id);
        notesSuccess.value = 'Application notes and materials saved.';
    } catch (e: unknown) {
        const errors = (e as { response?: { data?: { errors?: Record<string, string[]> } } })?.response?.data?.errors;
        if (errors) {
            const next: Record<string, string> = {};
            for (const [key, messages] of Object.entries(errors)) {
                next[key] = messages[0] ?? 'Invalid value.';
            }
            notesFieldErrors.value = next;
        }
        notesError.value = errorMessage(e, 'Failed to save application notes and materials.');
    } finally {
        notesSaving.value = false;
    }
}

async function loadPreparation(applicationId: number): Promise<void> {
    preparationLoading.value = true;
    preparationError.value = '';
    try {
        preparation.value = await fetchPreparation(applicationId);
        prepContent.value = preparation.value?.content ?? {};
        prepNotes.value = preparation.value?.notes ?? '';
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            preparationError.value = errorMessage(e, 'Failed to load application preparation.');
        }
        preparation.value = null;
        prepContent.value = {};
        prepNotes.value = '';
    } finally {
        preparationLoading.value = false;
    }
}

async function prepareMaterials(): Promise<void> {
    if (!application.value || preparing.value) return;
    if (!window.confirm('Prepare application materials using the existing AI provider? This may use mock or configured provider output and does not submit anything.')) return;
    preparing.value = true;
    preparationError.value = '';
    try {
        preparation.value = await prepareApplication(application.value.id);
        prepContent.value = preparation.value?.content ?? {};
        prepNotes.value = preparation.value?.notes ?? '';
    } catch (e: unknown) {
        preparationError.value = errorMessage(e, 'Failed to prepare application materials.');
    } finally {
        preparing.value = false;
    }
}

async function savePreparationMaterials(): Promise<void> {
    if (!application.value || prepSaving.value) return;
    prepSaving.value = true;
    prepSaveError.value = '';
    prepSaveSuccess.value = '';
    try {
        preparation.value = await savePreparation(application.value.id, prepContent.value, prepNotes.value);
        prepContent.value = preparation.value?.content ?? prepContent.value;
        prepNotes.value = preparation.value?.notes ?? prepNotes.value;
        if (application.value) void loadWorkflow(application.value.id);
        prepSaveSuccess.value = 'Preparation materials saved.';
    } catch (e: unknown) {
        prepSaveError.value = errorMessage(e, 'Failed to save preparation materials.');
    } finally {
        prepSaving.value = false;
    }
}

async function loadReadiness(applicationId: number): Promise<void> {
    readinessLoading.value = true;
    readinessError.value = '';
    try {
        const result = await getApplicationReadiness(applicationId);
        readiness.value = result.readiness;
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            readinessError.value = errorMessage(e, 'Failed to load application readiness.');
        }
        readiness.value = null;
    } finally {
        readinessLoading.value = false;
    }
}

async function toggleReadinessItem(item: { id: string; completed?: boolean }): Promise<void> {
    if (!application.value || readinessUpdating.value || !readiness.value) return;
    readinessUpdating.value = true;
    readinessError.value = '';
    try {
        const completedItems = readiness.value.checklist
            .map((current) => (current.id === item.id ? { ...current, completed: !(current.completed ?? false) } : current))
            .filter((current) => current.completed)
            .map((current) => current.id);
        await updateReadinessProgress(application.value.id, completedItems);
        const refreshed = await getApplicationReadiness(application.value.id);
        readiness.value = refreshed.readiness;
        void loadWorkflow(application.value.id);
    } catch (e: unknown) {
        readinessError.value = errorMessage(e, 'Failed to update readiness progress.');
    } finally {
        readinessUpdating.value = false;
    }
}

async function loadExecution(applicationId: number): Promise<void> {
    executionLoading.value = true;
    executionError.value = '';
    try {
        const result = await getExecution(applicationId);
        execution.value = result.execution;
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            executionError.value = errorMessage(e, 'Failed to load execution assistance.');
        }
        execution.value = null;
    } finally {
        executionLoading.value = false;
    }
}

async function saveExecutionReview(): Promise<void> {
    if (!application.value || executionReviewing.value || !execution.value) return;
    executionReviewing.value = true;
    executionError.value = '';
    try {
        const result = await reviewExecution(application.value.id, { manual_notes: executionReviewNotes.value });
        execution.value = result.execution;
    } catch (e: unknown) {
        executionError.value = errorMessage(e, 'Failed to save execution review notes.');
    } finally {
        executionReviewing.value = false;
    }
}

async function confirmExecutionOutcome(): Promise<void> {
    if (!application.value || executionConfirming.value || !execution.value) return;
    if (!window.confirm('Record this execution outcome? This only records your manual confirmation and does not submit the application.')) return;
    executionConfirming.value = true;
    executionConfirmError.value = '';
    try {
        const result = await confirmExecution(application.value.id, {
            explicit_user_confirmation: true,
            outcome: executionConfirmOutcome.value,
            evidence: executionEvidence.value || null,
            evidence_type: executionEvidenceType.value,
        });
        execution.value = result.execution;
        try {
            application.value = await getApplication(application.value.id);
        } catch {
            // Keep execution state even if application detail refresh fails.
        }
        if (application.value) void loadWorkflow(application.value.id);
    } catch (e: unknown) {
        executionConfirmError.value = errorMessage(e, 'Failed to record execution outcome.');
    } finally {
        executionConfirming.value = false;
    }
}

async function associateResume(): Promise<void> {
    if (!application.value || resumeSaving.value) return;
    resumeSaving.value = true;
    resumeError.value = '';
    resumeSuccess.value = '';
    try {
        const updated = await updateApplication(application.value.id, { resume_id: selectedResumeId.value });
        application.value = updated;
        selectedResumeId.value = updated.resume_id ?? null;
        syncNotesForm(updated);
        void loadWorkflow(updated.id);
        resumeSuccess.value = 'Resume association saved.';
    } catch (e: unknown) {
        resumeError.value = errorMessage(e, 'Failed to update the associated resume.');
    } finally {
        resumeSaving.value = false;
    }
}

async function exportDocument(kind: 'cover-letter' | 'resume', format: 'pdf' | 'docx'): Promise<void> {
    if (!application.value || exportingDocument.value) return;
    const key = `${kind}-${format}`;
    exportingDocument.value = key;
    exportError.value = '';
    try {
        const blob = await exportApplicationDocument(application.value.id, kind, format);
        const url = URL.createObjectURL(blob);
        const anchor = document.createElement('a');
        anchor.href = url;
        anchor.download = kind === 'cover-letter' ? `cover-letter.${format}` : `resume-draft.${format}`;
        document.body.appendChild(anchor);
        anchor.click();
        anchor.remove();
        URL.revokeObjectURL(url);
    } catch (e: unknown) {
        exportError.value = errorMessage(e, 'Failed to export the document.');
    } finally {
        exportingDocument.value = '';
    }
}

function currentResumeName(): string {
    if (!application.value?.resume_id) return 'No resume associated';
    const resume = resumes.value.find((item) => item.id === application.value?.resume_id);
    return resume?.original_name || `Resume #${application.value.resume_id}`;
}

function hasCoverLetterExport(): boolean {
    return Boolean(preparation.value?.content?.cover_letter);
}

async function loadWorkflow(applicationId: number): Promise<void> {
    workflowLoading.value = true;
    workflowError.value = '';
    try {
        const result = await getApplicationWorkflow(applicationId);
        workflow.value = result.workflow;
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            workflowError.value = errorMessage(e, 'Failed to load application workflow.');
        }
        workflow.value = null;
    } finally {
        workflowLoading.value = false;
    }
}

function workflowActionLabel(action: string | null): string {
    if (action === 'track') return 'Track application';
    if (action === 'prepare') return 'Prepare materials';
    if (action === 'export') return 'Export documents';
    if (action === 'external_apply') return 'Apply externally';
    if (action === 'interview_prep') return 'Interview prep';
    if (action === 'follow_up') return 'Follow-up';
    return action ?? '';
}

function scrollToSection(id: string): void {
    const element = document.getElementById(id);
    if (element) element.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function workflowStepStatusClass(status: string | undefined): string {
    if (status === 'completed') return 'bg-emerald-100 text-emerald-800 ring-emerald-200';
    if (status === 'pending') return 'bg-amber-50 text-amber-800 ring-amber-200';
    if (status === 'optional') return 'bg-slate-100 text-slate-600 ring-slate-200';
    return 'bg-slate-100 text-slate-600 ring-slate-200';
}

function workflowAction(action: string | null | undefined): void {
    if (action === 'track') scrollToSection('application-tracking');
    else if (action === 'prepare') scrollToSection('application-preparation');
    else if (action === 'export') scrollToSection('application-documents');
    else if (action === 'external_apply') scrollToSection('application-execution');
}

async function loadFollowUp(applicationId: number): Promise<void> {
    followUpLoading.value = true;
    followUpError.value = '';
    try {
        followUpDraft.value = await fetchFollowUp(applicationId);
        followUpSubject.value = followUpDraft.value?.subject ?? '';
        followUpBody.value = followUpDraft.value?.body ?? '';
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            followUpError.value = errorMessage(e, 'Failed to load follow-up draft.');
        }
        followUpDraft.value = null;
        followUpSubject.value = '';
        followUpBody.value = '';
    } finally {
        followUpLoading.value = false;
    }
}

async function generateFollowUpDraft(): Promise<void> {
    if (!application.value || followUpGenerating.value) return;
    if (!window.confirm('Generate a follow-up draft? This uses the existing AI provider and does not send any message.')) return;
    followUpGenerating.value = true;
    followUpError.value = '';
    followUpSuccess.value = '';
    try {
        followUpDraft.value = await generateFollowUp(application.value.id);
        followUpSubject.value = followUpDraft.value?.subject ?? '';
        followUpBody.value = followUpDraft.value?.body ?? '';
        followUpSuccess.value = 'Follow-up draft generated. Review before use; it is not sent.';
    } catch (e: unknown) {
        followUpError.value = errorMessage(e, 'Failed to generate follow-up draft.');
    } finally {
        followUpGenerating.value = false;
    }
}

async function saveFollowUpDraft(): Promise<void> {
    if (!application.value || followUpSaving.value || !followUpDraft.value) return;
    followUpSaving.value = true;
    followUpError.value = '';
    followUpSuccess.value = '';
    try {
        followUpDraft.value = await saveFollowUp(application.value.id, {
            subject: followUpSubject.value,
            body: followUpBody.value,
        });
        followUpSubject.value = followUpDraft.value?.subject ?? followUpSubject.value;
        followUpBody.value = followUpDraft.value?.body ?? followUpBody.value;
        followUpSuccess.value = 'Follow-up draft saved. It remains a draft only.';
    } catch (e: unknown) {
        followUpError.value = errorMessage(e, 'Failed to save follow-up draft.');
    } finally {
        followUpSaving.value = false;
    }
}

async function loadInterviewPrep(applicationId: number): Promise<void> {
    interviewPrepLoading.value = true;
    interviewPrepError.value = '';
    try {
        interviewPrep.value = await fetchInterviewPrep(applicationId);
        interviewPrepNotes.value = interviewPrep.value?.notes ?? '';
        interviewPrepContent.value = interviewPrep.value?.content ?? {};
    } catch (e: unknown) {
        const status = requestStatus(e);
        if (status !== 404) {
            interviewPrepError.value = errorMessage(e, 'Failed to load interview preparation.');
        }
        interviewPrep.value = null;
        interviewPrepNotes.value = '';
        interviewPrepContent.value = {};
    } finally {
        interviewPrepLoading.value = false;
    }
}

async function generateInterviewPreparation(): Promise<void> {
    if (!application.value || interviewPrepGenerating.value) return;
    if (!window.confirm('Generate interview preparation? This uses the existing AI provider and creates draft content only.')) return;
    interviewPrepGenerating.value = true;
    interviewPrepError.value = '';
    interviewPrepSuccess.value = '';
    try {
        interviewPrep.value = await generateInterviewPrep(application.value.id);
        interviewPrepNotes.value = interviewPrep.value?.notes ?? '';
        interviewPrepContent.value = interviewPrep.value?.content ?? {};
        interviewPrepSuccess.value = 'Interview preparation generated. Review and edit before use.';
    } catch (e: unknown) {
        interviewPrepError.value = errorMessage(e, 'Failed to generate interview preparation.');
    } finally {
        interviewPrepGenerating.value = false;
    }
}

async function saveInterviewPreparation(): Promise<void> {
    if (!application.value || interviewPrepSaving.value || !interviewPrep.value) return;
    interviewPrepSaving.value = true;
    interviewPrepError.value = '';
    interviewPrepSuccess.value = '';
    try {
        interviewPrep.value = await saveInterviewPrep(application.value.id, {
            notes: interviewPrepNotes.value,
            content: interviewPrepContent.value,
        });
        interviewPrepNotes.value = interviewPrep.value?.notes ?? interviewPrepNotes.value;
        interviewPrepContent.value = interviewPrep.value?.content ?? interviewPrepContent.value;
        interviewPrepSuccess.value = 'Interview preparation saved.';
    } catch (e: unknown) {
        interviewPrepError.value = errorMessage(e, 'Failed to save interview preparation.');
    } finally {
        interviewPrepSaving.value = false;
    }
}

function executionStatusLabel(status: string | null | undefined): string {
    if (status === 'prepared') return 'Prepared';
    if (status === 'awaiting_user_action') return 'Awaiting manual submission';
    if (status === 'submitted_confirmed') return 'Manually confirmed by the user';
    if (status === 'failed') return 'Execution blocked';
    if (status === 'unknown') return 'Execution result unknown';
    return status || 'Not started';
}

async function reviewEvidence(): Promise<void> {
    if (!job.value || evidenceLoading.value) return;
    evidenceLoading.value = true;
    evidenceError.value = '';
    try {
        evidence.value = await getLatestEligibilityEvidence(job.value.id);
        evidencePresence.value = 'present';
    } catch (e: unknown) {
        const status = requestStatus(e);
        evidencePresence.value = status === 404 ? 'absent' : 'error';
        if (status !== 404) {
            evidenceError.value = errorMessage(e, 'Failed to load stored eligibility evidence.');
        }
    } finally {
        evidenceLoading.value = false;
    }
}

interface AnalysisHistoryRow {
    id: number;
    resume_id: number;
    status?: string | null;
}

async function loadResumes(): Promise<void> {
    if (resumesLoading.value) return;
    resumesLoading.value = true;
    resumesLoadError.value = '';
    try {
        const [allResumes, analyses] = await Promise.all([listResumes(), fetchAnalysisHistory()]);
        resumes.value = Array.isArray(allResumes) ? allResumes : [];
        const completedIds = new Set(
            (analyses as AnalysisHistoryRow[])
                .filter((analysis) => analysis && analysis.status === 'completed' && Number.isFinite(Number(analysis.resume_id)))
                .map((analysis) => Number(analysis.resume_id)),
        );
        analyzedResumeIds.value = completedIds;
        if (selectedResumeId.value === null && resumes.value.length > 0) {
            selectedResumeId.value = resumes.value[0].id;
        }
        if (evidenceResumeId.value === null || !completedIds.has(evidenceResumeId.value)) {
            evidenceResumeId.value = resumes.value.find((resume) => completedIds.has(resume.id))?.id ?? null;
        }
    } catch {
        resumesLoadError.value = 'Could not load your resumes right now. Check your connection and try again.';
    } finally {
        resumesLoading.value = false;
    }
}

async function createEvidence(): Promise<void> {
    if (!job.value || evidenceResumeId.value === null || creatingEvidence.value) return;
    if (!analyzedResumes.value.some((resume) => resume.id === evidenceResumeId.value)) {
        createEvidenceError.value = 'Choose one of your analyzed resumes.';
        return;
    }
    creatingEvidence.value = true;
    createEvidenceError.value = '';
    try {
        evidence.value = await createEligibilityEvidence(job.value.id, evidenceResumeId.value);
        evidencePresence.value = 'present';
    } catch (e: unknown) {
        createEvidenceError.value = errorMessage(e, 'Failed to create stored eligibility evidence.');
    } finally {
        creatingEvidence.value = false;
    }
}

function goBack(): void {
    if (window.history.length > 1) {
        router.back();
    } else {
        void router.push({ name: 'jobs' });
    }
}

const jobId = computed(() => {
    const raw = Array.isArray(route.params.id) ? route.params.id[0] : route.params.id;
    const parsed = Number.parseInt(String(raw ?? ''), 10);
    return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
});

watch(jobId, (id) => {
    if (id === null) {
        notFound.value = true;
        loading.value = false;
        detail!.value = null;
        return;
    }
    void loadJob(id);
}, { immediate: true });

onMounted(() => {
    void loadResumes();
});
</script>

<template>
    <div>
        <PageHeading title="Job details" description="Review one exact job listing, bookmark it and inspect stored eligibility evidence." />

        <div class="mb-4">
            <button type="button" class="text-sm font-medium text-emerald-700 hover:text-emerald-800" @click="goBack">
                ← Back
            </button>
        </div>

        <p v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500 shadow-sm">
            Loading job details…
        </p>

        <div v-else-if="notFound" class="rounded-xl border border-red-200 bg-red-50 p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-red-900">Job not found</p>
            <p class="mt-1 text-sm text-red-700">This job ID does not exist or is no longer available.</p>
            <router-link to="/jobs" class="mt-3 inline-block rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400">
                Browse jobs
            </router-link>
        </div>

        <div v-else-if="unauthorized" class="rounded-xl border border-red-200 bg-red-50 p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-red-900">Access denied</p>
            <p class="mt-1 text-sm text-red-700">You do not have access to this job listing.</p>
            <router-link to="/jobs" class="mt-3 inline-block rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400">
                Browse jobs
            </router-link>
        </div>

        <p v-else-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
            <button type="button" class="ml-3 rounded border border-red-300 px-2 py-0.5 text-xs font-medium hover:bg-red-100" @click="jobId && loadJob(jobId)">
                Retry
            </button>
        </p>

        <article v-else-if="job" class="space-y-4">
            <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div class="min-w-0 flex-1">
                        <h2 class="text-xl font-semibold text-slate-900">{{ job.title }}</h2>
                        <p class="mt-1 text-sm text-slate-700">{{ job.company_name }}</p>
                        <p class="mt-1 text-sm text-slate-500">
                            {{ [job.location, job.country].filter(Boolean).join(', ') || 'Location not provided' }}
                            · {{ remoteLabel(job.remote_type) }}
                            <span v-if="job.employment_type"> · {{ job.employment_type }}</span>
                        </p>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        <button
                            type="button"
                            class="rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors disabled:opacity-60"
                            :class="saved ? 'border-emerald-300 bg-emerald-50 text-emerald-700' : 'border-slate-300 text-slate-700 hover:bg-slate-50'"
                            :disabled="saving"
                            @click="toggleSave"
                        >
                            {{ saving ? 'Saving…' : saved ? 'Saved' : 'Save' }}
                        </button>
                        <a
                            v-if="safeExternalUrl(detail!.apply_url)"
                            :href="safeExternalUrl(detail!.apply_url) ?? undefined"
                            target="_blank"
                            rel="noopener noreferrer"
                            class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700"
                        >
                            Open original listing
                        </a>
                    </div>
                </div>

                <p v-if="saveError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ saveError }}</p>

                <dl class="mt-4 grid gap-2 text-sm text-slate-700 sm:grid-cols-2">
                    <div><dt class="font-medium">Salary:</dt> <dd class="inline">{{ salaryLabel(job) }}</dd></div>
                    <div><dt class="font-medium">Sponsorship:</dt> <dd class="inline">{{ sponsorshipLabel(job.sponsorship_status) }}</dd></div>
                    <div><dt class="font-medium">Source:</dt> <dd class="inline">{{ job.source?.name || 'Not provided' }}</dd></div>
                    <div><dt class="font-medium">Posted:</dt> <dd class="inline">{{ formatDate(job.posted_at) }}</dd></div>
                    <div v-if="job.application_deadline"><dt class="font-medium">Application deadline:</dt> <dd class="inline">{{ formatDate(job.application_deadline) }}</dd></div>
                    <div v-if="job.expires_at"><dt class="font-medium">Expires:</dt> <dd class="inline">{{ formatDate(job.expires_at) }}</dd></div>
                </dl>

                <p v-if="job.sponsorship_evidence" class="mt-3 text-sm text-slate-700">
                    <span class="font-medium">Sponsorship evidence:</span> {{ job.sponsorship_evidence }}
                </p>
            </section>

            <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h3 class="text-base font-semibold text-slate-900">Description</h3>
                <p v-if="job.description" class="mt-2 whitespace-pre-line text-sm text-slate-700">{{ job.description }}</p>
                <p v-else class="mt-2 text-sm text-slate-500">No description provided.</p>

                <div v-if="job.requirements" class="mt-4">
                    <h3 class="text-base font-semibold text-slate-900">Requirements</h3>
                    <p class="mt-2 whitespace-pre-line text-sm text-slate-700">{{ job.requirements }}</p>
                </div>

                <div v-if="job.required_skills?.length" class="mt-4">
                    <h3 class="text-base font-semibold text-slate-900">Required skills</h3>
                    <div class="mt-2 flex flex-wrap gap-1.5">
                        <span v-for="skill in job.required_skills" :key="skill" class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{{ skill }}</span>
                    </div>
                </div>

                <div v-if="job.preferred_skills?.length" class="mt-4">
                    <h3 class="text-base font-semibold text-slate-900">Preferred skills</h3>
                    <div class="mt-2 flex flex-wrap gap-1.5">
                        <span v-for="skill in job.preferred_skills" :key="skill" class="rounded-full bg-slate-50 px-2 py-0.5 text-xs text-slate-600 ring-1 ring-slate-200">{{ skill }}</span>
                    </div>
                </div>

                <div v-if="detail!.match" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-3">
                    <h3 class="text-sm font-semibold text-slate-900">Match (deterministic)</h3>
                    <p class="mt-1 text-sm text-slate-700">Score: <span class="font-medium">{{ detail!.match.score ?? 0 }}%</span></p>
                    <p v-if="detail!.match.eligibility_summary?.reason" class="mt-1 text-sm text-slate-600">{{ detail!.match.eligibility_summary.reason }}</p>
                    <div v-if="detail!.match.matched_skills?.length" class="mt-2 flex flex-wrap gap-1">
                        <span v-for="skill in detail!.match.matched_skills" :key="skill" class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs text-emerald-700 ring-1 ring-emerald-200">{{ skill }}</span>
                    </div>
                    <div v-if="detail!.match.missing_skills?.length" class="mt-2 flex flex-wrap gap-1">
                        <span v-for="skill in detail!.match.missing_skills" :key="skill" class="rounded-full bg-red-50 px-2 py-0.5 text-xs text-red-700 ring-1 ring-red-200">{{ skill }}</span>
                    </div>
                </div>
            </section>

            <section id="application-tracking" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application tracking</h3>
                    <p class="text-xs text-slate-500">Tracking creates an internal record only. It does not submit anything to the employer.</p>
                </div>

                <p v-if="trackError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ trackError }}</p>

                <div v-if="applicationLoading" class="mt-3 text-sm text-slate-500">Checking application status…</div>

                <div v-else-if="application" class="mt-3 rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-900">
                    <p><span class="font-medium">Status:</span> {{ application.status }}</p>
                    <p v-if="application.created_at" class="mt-1"><span class="font-medium">Tracked:</span> {{ formatDate(application.created_at) }}</p>

                    <div class="mt-3 flex flex-wrap items-end gap-2">
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-emerald-900">Update status</span>
                            <select v-model="selectedStatus" class="rounded-lg border border-emerald-300 bg-white px-3 py-2 text-sm text-slate-900">
                                <option v-for="status in applicationStatuses" :key="status" :value="status">{{ status }}</option>
                            </select>
                        </label>
                        <button
                            type="button"
                            class="rounded-lg border border-emerald-300 bg-white px-3 py-1.5 text-xs font-semibold text-emerald-800 hover:bg-emerald-100 disabled:opacity-60"
                            :disabled="statusUpdating || selectedStatus === application.status"
                            @click="updateStatus"
                        >
                            {{ statusUpdating ? 'Updating…' : 'Update status' }}
                        </button>
                    </div>
                    <p v-if="statusError" class="mt-2 text-sm text-red-700" role="alert">{{ statusError }}</p>
                    <p class="mt-2 text-xs text-emerald-800">Status changes update your internal tracking record only.</p>

                    <div class="mt-3">
                        <router-link to="/applications" class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700">
                            View in Applications
                        </router-link>
                    </div>
                </div>

                <div v-else class="mt-3">
                    <button
                        type="button"
                        class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60"
                        :disabled="tracking"
                        @click="trackApplication"
                    >
                        {{ tracking ? 'Tracking…' : 'Track Application' }}
                    </button>
                </div>
            </section>

            <section id="application-notes" v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application notes and materials</h3>
                    <p class="text-xs text-slate-500">Private tracking information. Saving does not submit anything to the employer.</p>
                </div>

                <p v-if="notesError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ notesError }}</p>
                <p v-if="notesSuccess" class="mt-3 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{{ notesSuccess }}</p>

                <div class="mt-4 grid gap-4 md:grid-cols-2">
                    <label class="block text-sm md:col-span-2">
                        <span class="mb-1 block font-medium text-slate-700">Private notes</span>
                        <textarea v-model="notesForm.notes" rows="4" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        <p v-if="notesFieldErrors.notes" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.notes }}</p>
                    </label>

                    <label class="block text-sm md:col-span-2">
                        <span class="mb-1 block font-medium text-slate-700">Cover letter</span>
                        <textarea v-model="notesForm.cover_letter" rows="4" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        <p v-if="notesFieldErrors.cover_letter" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.cover_letter }}</p>
                    </label>

                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Associated resume</span>
                        <select v-model="notesForm.resume_id" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                            <option :value="null">No resume selected</option>
                            <option v-for="resume in resumes" :key="resume.id" :value="resume.id">
                                {{ resume.original_name || `Resume #${resume.id}` }}
                            </option>
                        </select>
                        <p v-if="notesFieldErrors.resume_id" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.resume_id }}</p>
                    </label>

                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Follow-up date</span>
                        <input v-model="notesForm.follow_up_date" type="date" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        <p v-if="notesFieldErrors.follow_up_date" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.follow_up_date }}</p>
                    </label>

                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Interview date/time</span>
                        <input v-model="notesForm.interview_date" type="datetime-local" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        <p v-if="notesFieldErrors.interview_date" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.interview_date }}</p>
                    </label>

                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Source</span>
                        <input v-model="notesForm.source" type="text" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="manual, referral, portal..." />
                        <p v-if="notesFieldErrors.source" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.source }}</p>
                    </label>

                    <label class="block text-sm md:col-span-2">
                        <span class="mb-1 block font-medium text-slate-700">Interview notes</span>
                        <textarea v-model="notesForm.interview_notes" rows="3" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        <p v-if="notesFieldErrors.interview_notes" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.interview_notes }}</p>
                    </label>

                    <label class="block text-sm md:col-span-2">
                        <span class="mb-1 block font-medium text-slate-700">External application URL</span>
                        <input v-model="notesForm.external_application_url" type="url" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="https://..." />
                        <p v-if="notesFieldErrors.external_application_url" class="mt-1 text-xs text-red-700">{{ notesFieldErrors.external_application_url }}</p>
                    </label>
                </div>

                <div class="mt-4">
                    <button
                        type="button"
                        class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60"
                        :disabled="notesSaving"
                        @click="saveNotesAndMaterials"
                    >
                        {{ notesSaving ? 'Saving…' : 'Save notes and materials' }}
                    </button>
                </div>
            </section>

            <section id="application-preparation" v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application preparation and execution assistant</h3>
                    <p class="text-xs text-slate-500">Internal preparation only. No external application is submitted automatically.</p>
                </div>

                <p v-if="preparationError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ preparationError }}</p>
                <p v-if="preparationLoading" class="mt-3 text-sm text-slate-500">Loading preparation…</p>

                <div v-if="preparation" class="mt-3 space-y-3">
                    <div v-if="preparation.content?.is_mock_draft" class="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs font-medium text-amber-800">
                        Mock-generated draft. Review and edit before use.
                    </div>
                    <p v-if="preparation.content?.summary" class="text-sm text-slate-700">{{ preparation.content.summary }}</p>
                    <div v-if="preparation.content?.skills_to_highlight?.length" class="flex flex-wrap gap-1.5">
                        <span v-for="skill in preparation.content.skills_to_highlight" :key="skill" class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs text-emerald-700 ring-1 ring-emerald-200">{{ skill }}</span>
                    </div>
                    <div v-if="preparation.content?.experience_bullets?.length">
                        <p class="text-xs font-medium text-slate-700">Suggested experience bullets</p>
                        <ul class="mt-1 list-disc pl-4 text-xs text-slate-600">
                            <li v-for="(bullet, index) in preparation.content.experience_bullets" :key="index">{{ bullet }}</li>
                        </ul>
                    </div>
                    <div v-if="preparation.content?.cover_letter">
                        <p class="text-xs font-medium text-slate-700">Generated cover letter draft</p>
                        <textarea v-model="prepContent.cover_letter" rows="5" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                    </div>
                    <div v-if="preparation.content?.missing_info?.length">
                        <p class="text-xs font-medium text-amber-800">Missing or unverified information</p>
                        <ul class="mt-1 list-disc pl-4 text-xs text-amber-700">
                            <li v-for="(item, index) in preparation.content.missing_info" :key="index">{{ item }}</li>
                        </ul>
                    </div>
                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Preparation notes</span>
                        <textarea v-model="prepNotes" rows="3" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                    </label>
                    <p class="text-xs text-slate-500">
                        Provenance:
                        {{ preparation.content?.generated_by_provider || 'unknown provider' }}
                        /
                        {{ preparation.content?.generated_by_model || 'unknown model' }}
                    </p>
                </div>

                <div v-else-if="!preparationLoading" class="mt-3 text-sm text-slate-500">
                    No preparation has been generated yet.
                </div>

                <div class="mt-4 flex flex-wrap gap-2">
                    <button type="button" class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60" :disabled="preparing" @click="prepareMaterials">
                        {{ preparing ? 'Preparing…' : (preparation ? 'Regenerate preparation' : 'Prepare application materials') }}
                    </button>
                    <button v-if="preparation" type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="prepSaving" @click="savePreparationMaterials">
                        {{ prepSaving ? 'Saving…' : 'Save preparation' }}
                    </button>
                </div>
                <p v-if="prepSaveError" class="mt-2 text-sm text-red-700" role="alert">{{ prepSaveError }}</p>
                <p v-if="prepSaveSuccess" class="mt-2 text-sm text-emerald-700" role="status">{{ prepSaveSuccess }}</p>

                <div class="mt-5 border-t border-slate-100 pt-4">
                    <p class="text-sm font-medium text-slate-900">Readiness checklist</p>
                    <p v-if="readinessLoading" class="mt-2 text-sm text-slate-500">Loading readiness…</p>
                    <p v-else-if="readinessError" class="mt-2 text-sm text-red-700" role="alert">{{ readinessError }}</p>
                    <div v-else-if="readiness" class="mt-2">
                        <p class="text-xs text-slate-600">{{ readiness.readiness_label }} · {{ readiness.completed_count }}/{{ readiness.total_count }} complete</p>
                        <p class="mt-1 text-xs text-slate-600">{{ readiness.summary }}</p>
                        <div class="mt-3 space-y-2">
                            <label v-for="item in readiness.checklist" :key="item.id" class="flex items-start gap-2 rounded-md border border-slate-200 bg-white p-2 text-xs">
                                <input type="checkbox" class="mt-0.5 rounded border-slate-300" :checked="item.completed" :disabled="readinessUpdating" @change="toggleReadinessItem(item)" />
                                <span class="min-w-0 flex-1">
                                    <span class="font-medium text-slate-800">{{ item.label }}</span>
                                    <span v-if="item.reason" class="block text-slate-600">{{ item.reason }}</span>
                                </span>
                            </label>
                        </div>
                        <p v-if="readiness.disclaimer" class="mt-2 text-[11px] text-slate-500">{{ readiness.disclaimer }}</p>
                    </div>
                </div>

                <div id="application-execution" class="mt-5 border-t border-slate-100 pt-4">
                    <p class="text-sm font-medium text-slate-900">Execution assistance status</p>
                    <p v-if="executionLoading" class="mt-2 text-sm text-slate-500">Loading execution assistance…</p>
                    <p v-else-if="executionError" class="mt-2 text-sm text-red-700" role="alert">{{ executionError }}</p>
                    <div v-else-if="execution" class="mt-2 space-y-2 text-sm text-slate-700">
                        <p><span class="font-medium">Status:</span> {{ executionStatusLabel(execution.execution_status) }}</p>
                        <p class="text-xs text-slate-500">Internal execution tracking only. No external application is submitted automatically.</p>
                        <p v-if="safeExternalUrl(execution.apply_url)" class="break-all text-xs">
                            Apply URL: <a :href="safeExternalUrl(execution.apply_url) ?? undefined" target="_blank" rel="noopener noreferrer" class="text-emerald-700 underline">Open external application ↗</a>
                        </p>
                        <p v-if="execution.warnings?.length" class="text-xs text-amber-800">{{ execution.warnings.join(' ') }}</p>
                        <p v-if="execution.errors?.length" class="text-xs text-red-700">{{ execution.errors.join(' ') }}</p>
                        <div v-if="execution.manual_actions_required?.length" class="rounded-lg border border-slate-200 bg-slate-50 p-3 text-xs text-slate-700">
                            <p class="font-medium text-slate-900">Manual requirements</p>
                            <ul class="mt-1 list-disc pl-4">
                                <li v-for="(item, index) in execution.manual_actions_required" :key="index">{{ item }}</li>
                            </ul>
                        </div>
                        <div v-if="execution.evidence_record" class="rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-xs text-emerald-900">
                            <p class="font-medium">Recorded execution evidence</p>
                            <p class="mt-1"><span class="font-medium">Type:</span> {{ execution.evidence_record.type || 'user_reported_note' }}</p>
                            <p class="mt-1"><span class="font-medium">Description:</span> {{ execution.evidence_record.description }}</p>
                            <p class="mt-1"><span class="font-medium">Verification:</span> {{ execution.evidence_record.verification || 'user_reported_unverified' }}</p>
                            <p v-if="execution.evidence_record.confirmed_at" class="mt-1"><span class="font-medium">Recorded at:</span> {{ formatDateTime(execution.evidence_record.confirmed_at) }}</p>
                        </div>
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-slate-700">Execution review notes</span>
                            <textarea v-model="executionReviewNotes" rows="3" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        </label>
                        <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="executionReviewing" @click="saveExecutionReview">
                            {{ executionReviewing ? 'Saving…' : 'Save review notes' }}
                        </button>
                        <div class="mt-2 flex flex-wrap items-end gap-2">
                            <label class="block text-sm">
                                <span class="mb-1 block font-medium text-slate-700">Record outcome</span>
                                <select v-model="executionConfirmOutcome" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                                    <option value="awaiting_user_action">Awaiting user action</option>
                                    <option value="failed">Failed</option>
                                    <option value="submitted">Submitted (requires evidence)</option>
                                </select>
                            </label>
                            <label class="block text-sm">
                                <span class="mb-1 block font-medium text-slate-700">Evidence</span>
                                <input v-model="executionEvidence" type="text" class="rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="Confirmation reference or note" />
                            </label>
                            <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="executionConfirming" @click="confirmExecutionOutcome">
                                {{ executionConfirming ? 'Recording…' : 'Record outcome' }}
                            </button>
                        </div>
                        <p v-if="executionConfirmError" class="mt-2 text-sm text-red-700" role="alert">{{ executionConfirmError }}</p>
                        <p class="mt-2 text-xs text-slate-500">Recording an outcome only updates internal tracking. It does not submit an application.</p>
                    </div>
                    <div v-else class="mt-2 text-sm text-slate-500">
                        No execution assistance has been started for this application. Execution preparation that can trigger browser automation is intentionally not started from this page.
                    </div>
                </div>
            </section>

            <section v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application workflow</h3>
                    <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="workflowLoading" @click="application && loadWorkflow(application.id)">
                        {{ workflowLoading ? 'Loading…' : 'Refresh workflow' }}
                    </button>
                </div>
                <p v-if="workflowError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ workflowError }}</p>
                <p v-if="workflowLoading" class="mt-3 text-sm text-slate-500">Loading workflow…</p>
                <div v-else-if="workflow" class="mt-3 space-y-3">
                    <p class="text-sm text-slate-700">
                        Current stage: <span class="font-semibold">{{ workflow.current_stage }}</span>
                        · {{ workflow.completed_count }}/{{ workflow.total_count }} steps
                    </p>
                    <div class="h-2 w-full overflow-hidden rounded-full bg-slate-100">
                        <div class="h-full bg-emerald-500 transition-all" :style="{ width: (workflow.completed_count / workflow.total_count * 100) + '%' }"></div>
                    </div>
                    <p class="text-xs text-slate-600">{{ workflow.readiness_label }} · Match score: {{ workflow.match_score }}%</p>
                    <div class="space-y-2">
                        <div v-for="step in workflow.steps" :key="step.key" class="flex flex-wrap items-start justify-between gap-2 rounded-md border border-slate-200 bg-slate-50 p-2">
                            <div class="min-w-0 flex-1">
                                <p class="text-sm font-medium text-slate-900">{{ step.label }}</p>
                                <p v-if="step.reason" class="mt-0.5 text-xs text-slate-600">{{ step.reason }}</p>
                            </div>
                            <div class="flex flex-wrap items-center gap-2">
                                <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="workflowStepStatusClass(step.status)">
                                    {{ step.completed ? 'Completed' : step.status }}
                                </span>
                                <button v-if="step.action" type="button" class="rounded-lg border border-slate-300 px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-100" @click="workflowAction(step.action)">
                                    {{ workflowActionLabel(step.action) }}
                                </button>
                            </div>
                        </div>
                    </div>
                    <p class="text-xs text-slate-500">{{ workflow.disclaimer }}</p>
                </div>
                <div v-else class="mt-3 text-sm text-slate-500">No workflow state is available.</div>
            </section>

            <section id="application-documents" v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application documents and resume</h3>
                    <p class="text-xs text-slate-500">Document preparation only. No document is uploaded to an employer automatically.</p>
                </div>

                <p v-if="resumeError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ resumeError }}</p>
                <p v-if="resumeSuccess" class="mt-3 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{{ resumeSuccess }}</p>
                <p v-if="exportError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ exportError }}</p>

                <div class="mt-4 grid gap-4 md:grid-cols-2">
                    <div class="rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-700">
                        <p class="font-medium text-slate-900">Current resume</p>
                        <p class="mt-1">{{ currentResumeName() }}</p>
                        <p v-if="application.resume?.mime_type" class="mt-1 text-xs text-slate-500">{{ application.resume.mime_type }}</p>
                    </div>

                    <label class="block text-sm">
                        <span class="mb-1 block font-medium text-slate-700">Associate resume</span>
                        <select v-model="selectedResumeId" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                            <option :value="null">No resume selected</option>
                            <option v-for="resume in resumes" :key="resume.id" :value="resume.id">
                                {{ resume.original_name || `Resume #${resume.id}` }}
                            </option>
                        </select>
                        <button
                            type="button"
                            class="mt-2 rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60"
                            :disabled="resumeSaving"
                            @click="associateResume"
                        >
                            {{ resumeSaving ? 'Saving…' : 'Save resume association' }}
                        </button>
                    </label>
                </div>

                <div class="mt-5">
                    <p class="text-sm font-medium text-slate-900">Document exports</p>
                    <p class="mt-1 text-xs text-slate-500">Exports use prepared application data and do not send documents to an employer.</p>
                    <div class="mt-3 flex flex-wrap gap-2">
                        <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="exportingDocument !== '' || !hasCoverLetterExport()" @click="exportDocument('cover-letter', 'pdf')">
                            {{ exportingDocument === 'cover-letter-pdf' ? 'Exporting…' : 'Cover letter PDF' }}
                        </button>
                        <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="exportingDocument !== '' || !hasCoverLetterExport()" @click="exportDocument('cover-letter', 'docx')">
                            {{ exportingDocument === 'cover-letter-docx' ? 'Exporting…' : 'Cover letter DOCX' }}
                        </button>
                        <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="exportingDocument !== ''" @click="exportDocument('resume', 'pdf')">
                            {{ exportingDocument === 'resume-pdf' ? 'Exporting…' : 'Resume PDF' }}
                        </button>
                        <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="exportingDocument !== ''" @click="exportDocument('resume', 'docx')">
                            {{ exportingDocument === 'resume-docx' ? 'Exporting…' : 'Resume DOCX' }}
                        </button>
                    </div>
                    <p v-if="!hasCoverLetterExport()" class="mt-2 text-xs text-slate-500">Cover letter export becomes available after a cover letter is prepared or entered.</p>
                </div>
            </section>

            <section v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Application timeline</h3>
                    <p class="text-xs text-slate-500">Recorded application history from persisted backend data.</p>
                </div>

                <p v-if="timelineError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ timelineError }}</p>
                <p v-if="applicationLoading" class="mt-3 text-sm text-slate-500">Loading application timeline…</p>

                <div v-else-if="application.status_histories?.length" class="mt-4 space-y-3">
                    <div v-for="event in sortedStatusHistory" :key="event.id" class="flex gap-3">
                        <div class="mt-1 h-2.5 w-2.5 shrink-0 rounded-full bg-emerald-500"></div>
                        <div class="min-w-0 flex-1 rounded-lg border border-slate-200 bg-slate-50 p-3">
                            <div class="flex flex-wrap items-center justify-between gap-2">
                                <p class="text-sm font-medium text-slate-900">
                                    {{ event.from_status ? `${event.from_status} → ${event.to_status}` : `Created as ${event.to_status}` }}
                                </p>
                                <p class="text-xs text-slate-500">{{ formatDateTime(event.created_at) }}</p>
                            </div>
                            <p v-if="event.notes" class="mt-1 text-sm text-slate-700">{{ event.notes }}</p>
                        </div>
                    </div>
                </div>

                <div v-else class="mt-3 rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-500">
                    No recorded application history is available yet.
                </div>
            </section>

            <section v-if="application" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Follow-up and interview preparation</h3>
                    <p class="text-xs text-slate-500">Drafts only. Nothing is sent automatically.</p>
                </div>

                <div class="mt-4 grid gap-4 md:grid-cols-2">
                    <div class="rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-700">
                        <p class="font-medium text-slate-900">Follow-up date</p>
                        <p class="mt-1">{{ application.follow_up_date || 'Not set' }}</p>
                        <p class="mt-1 text-xs text-slate-500">Edit in Application notes and materials.</p>
                    </div>
                    <div class="rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-700">
                        <p class="font-medium text-slate-900">Interview date</p>
                        <p class="mt-1">{{ application.interview_date ? new Date(application.interview_date).toLocaleString() : 'Not set' }}</p>
                        <p class="mt-1 text-xs text-slate-500">Edit in Application notes and materials.</p>
                    </div>
                </div>

                <div class="mt-5 border-t border-slate-100 pt-4">
                    <p class="text-sm font-medium text-slate-900">Follow-up draft</p>
                    <p v-if="followUpLoading" class="mt-2 text-sm text-slate-500">Loading follow-up draft…</p>
                    <p v-else-if="followUpError" class="mt-2 text-sm text-red-700" role="alert">{{ followUpError }}</p>
                    <div v-else class="mt-2 space-y-2">
                        <p v-if="followUpDraft" class="text-xs font-medium text-emerald-700">Saved draft only - not sent.</p>
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-slate-700">Subject</span>
                            <input v-model="followUpSubject" type="text" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        </label>
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-slate-700">Body</span>
                            <textarea v-model="followUpBody" rows="4" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        </label>
                        <div class="flex flex-wrap gap-2">
                            <button type="button" class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60" :disabled="followUpGenerating" @click="generateFollowUpDraft">
                                {{ followUpGenerating ? 'Generating…' : (followUpDraft ? 'Regenerate follow-up draft' : 'Generate follow-up draft') }}
                            </button>
                            <button v-if="followUpDraft" type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="followUpSaving" @click="saveFollowUpDraft">
                                {{ followUpSaving ? 'Saving…' : 'Save follow-up draft' }}
                            </button>
                        </div>
                        <p v-if="followUpSuccess" class="text-sm text-emerald-700" role="status">{{ followUpSuccess }}</p>
                    </div>
                </div>

                <div class="mt-5 border-t border-slate-100 pt-4">
                    <p class="text-sm font-medium text-slate-900">Interview preparation</p>
                    <p v-if="interviewPrepLoading" class="mt-2 text-sm text-slate-500">Loading interview preparation…</p>
                    <p v-else-if="interviewPrepError" class="mt-2 text-sm text-red-700" role="alert">{{ interviewPrepError }}</p>
                    <div v-else class="mt-2 space-y-3">
                        <div v-if="interviewPrep?.content?.questions?.length" class="space-y-2">
                            <div v-for="(question, index) in interviewPrep.content.questions" :key="index" class="rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm">
                                <p class="font-medium text-slate-900">{{ question.question }}</p>
                                <p v-if="question.category" class="mt-1 text-xs text-slate-500">{{ question.category }}</p>
                                <p v-if="question.suggested_answer" class="mt-2 whitespace-pre-line text-slate-700">{{ question.suggested_answer }}</p>
                            </div>
                        </div>
                        <div v-if="interviewPrep?.content?.missing_info?.length">
                            <p class="text-xs font-medium text-amber-800">Missing information</p>
                            <ul class="mt-1 list-disc pl-4 text-xs text-amber-700">
                                <li v-for="(item, index) in interviewPrep.content.missing_info" :key="index">{{ item }}</li>
                            </ul>
                        </div>
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-slate-700">Interview notes</span>
                            <textarea v-model="interviewPrepNotes" rows="4" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                        </label>
                        <div class="flex flex-wrap gap-2">
                            <button type="button" class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60" :disabled="interviewPrepGenerating" @click="generateInterviewPreparation">
                                {{ interviewPrepGenerating ? 'Generating…' : (interviewPrep ? 'Regenerate interview preparation' : 'Generate interview preparation') }}
                            </button>
                            <button v-if="interviewPrep" type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-60" :disabled="interviewPrepSaving" @click="saveInterviewPreparation">
                                {{ interviewPrepSaving ? 'Saving…' : 'Save interview preparation' }}
                            </button>
                        </div>
                        <p v-if="interviewPrepSuccess" class="text-sm text-emerald-700" role="status">{{ interviewPrepSuccess }}</p>
                        <p class="text-xs text-slate-500">Generated answers are drafts requiring user review. Provider/model provenance is not available from this endpoint.</p>
                    </div>
                </div>
            </section>

            <section id="eligibility-evidence" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <h3 class="text-base font-semibold text-slate-900">Stored eligibility evidence</h3>
                    <button
                        type="button"
                        class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-60"
                        :disabled="evidenceLoading"
                        @click="reviewEvidence"
                    >
                        {{ evidenceLoading ? 'Loading…' : 'Review stored evidence' }}
                    </button>
                </div>

                <p v-if="evidenceError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ evidenceError }}</p>

                <div v-if="evidencePresence === 'present' && evidence" class="mt-3 rounded-lg border border-slate-200 bg-slate-50 p-3 text-sm text-slate-700">
                    <p><span class="font-medium">Status:</span> {{ evidence.status }}</p>
                    <p><span class="font-medium">Score:</span> {{ evidence.score }}%</p>
                    <p v-if="evidence.resume"><span class="font-medium">Resume:</span> {{ evidence.resume.original_name || `Resume #${evidence.resume.id}` }}</p>
                    <p v-if="evidence.created_at"><span class="font-medium">Created:</span> {{ formatDate(evidence.created_at) }}</p>
                </div>
                <p v-else-if="evidencePresence === 'absent'" class="mt-3 text-sm text-slate-500">No stored eligibility evidence is available for this job.</p>

                <div class="mt-4 border-t border-slate-100 pt-4">
                    <p class="text-sm font-medium text-slate-900">Create stored evidence</p>
                    <p class="mt-1 text-xs text-slate-500">Uses one of your analyzed resumes. No evidence is created automatically by opening this page.</p>

                    <p v-if="resumesLoading" class="mt-3 flex items-center gap-2 text-sm text-slate-500" role="status">
                        <span class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-emerald-500" aria-hidden="true" />
                        Loading your resumes…
                    </p>

                    <div
                        v-else-if="resumesLoadError"
                        class="mt-3 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800"
                        role="alert"
                    >
                        {{ resumesLoadError }}
                        <button type="button" class="ml-1 font-semibold underline" @click="loadResumes">Retry</button>
                    </div>

                    <div v-else-if="analyzedResumes.length > 0" class="mt-3 flex flex-wrap items-end gap-2">
                        <label class="block text-sm">
                            <span class="mb-1 block font-medium text-slate-700">Resume</span>
                            <select v-model="evidenceResumeId" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                                <option v-for="resume in analyzedResumes" :key="resume.id" :value="resume.id">
                                    {{ resume.original_name || `Resume #${resume.id}` }}
                                </option>
                            </select>
                        </label>
                        <button
                            type="button"
                            class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60"
                            :disabled="creatingEvidence || evidenceResumeId === null"
                            @click="createEvidence"
                        >
                            {{ creatingEvidence ? 'Creating…' : 'Create evidence' }}
                        </button>
                    </div>

                    <div v-else class="mt-3 rounded-lg border border-slate-200 bg-slate-50 p-3 text-xs leading-5 text-slate-600">
                        <template v-if="resumes.length === 0">
                            <p class="font-medium text-slate-800">No resume uploaded yet</p>
                            <p class="mt-0.5">Upload a PDF or DOCX resume in My Profile, then analyze it. Stored evidence can only be created from a resume with a completed analysis.</p>
                        </template>
                        <template v-else>
                            <p class="font-medium text-slate-800">No analyzed resume yet</p>
                            <p class="mt-0.5">Your uploaded resume has not been analyzed yet. Run Resume Analysis in My Profile first, then come back here to create stored evidence.</p>
                        </template>
                        <router-link
                            :to="{ name: 'profile' }"
                            class="mt-2 inline-flex items-center gap-1 font-semibold text-emerald-700 hover:underline"
                        >
                            Go to My Profile
                            <svg class="h-3 w-3" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                                <path stroke-linecap="round" stroke-linejoin="round" d="M3.5 8.5 8.5 3.5M4.5 3.5h4v4" />
                            </svg>
                        </router-link>
                    </div>

                    <p v-if="createEvidenceError" class="mt-2 text-sm text-red-700" role="alert">{{ createEvidenceError }}</p>
                </div>
            </section>
        </article>
    </div>
</template>