<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    createApplication,
    listApplications,
    updateApplication,
    updateApplicationStatus,
    deleteApplication,
    fetchPreparation,
    prepareApplication,
    regeneratePreparation,
    fetchInterviewPrep,
    generateInterviewPrep,
    fetchFollowUp,
    generateFollowUp,
    saveFollowUp,
    getExecution,
    prepareExecution,
    reviewExecution,
    confirmExecution,
} from '@/services/application';
import { getApplicationReadiness, getApplicationWorkflow, updateReadinessProgress } from '@/services/job';
import type { ReadinessAssessment, WorkflowSummary } from '@/types/job';
import type { Application, ApplicationStatus, ExecutionState } from '@/types/application';
import { safeExternalUrl } from '@/utils/url';

const loading = ref(true);
const error = ref('');
const applications = ref<Application[]>([]);
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);

const statusFilter = ref('');
const q = ref('');
const expanded = ref<number | null>(null);
const updating = ref<number | null>(null);

// Lifecycle edit state
const editingLifecycle = ref<number | null>(null);
const lifecycleForm = ref({ follow_up_date: '', reminder_at: '', interview_notes: '' });

const editingMaterials = ref<number | null>(null);
const materialForm = ref({ cover_letter: '', notes: '', resume_id: null as number | null, interview_date: '' });

// Preparation (application materials) state
const preparations = ref<Record<number, any>>({});
const preparing = ref<number | null>(null);

// Readiness / pre-apply checklist state
const readiness = ref<Record<number, ReadinessAssessment>>({});
const readinessLoading = ref<number | null>(null);
const readinessError = ref<Record<number, string>>({});

// Unified application workflow state
const workflow = ref<Record<number, WorkflowSummary>>({});
const workflowLoading = ref<number | null>(null);

// Interview prep state
const interviewPreps = ref<Record<number, any>>({});
const generatingInterview = ref<number | null>(null);

// Follow-up draft state
const followUps = ref<Record<number, any>>({});
const generatingFollowUp = ref<number | null>(null);

// Execution assistant state (guided, manual-only)
const executions = ref<Record<number, ExecutionState>>({});
const executionLoading = ref<number | null>(null);
const executionError = ref<Record<number, string>>({});
const executionConfirm = ref<Record<number, { explicit: boolean; outcome: 'submitted' | 'failed' | 'awaiting_user_action' | 'unknown'; evidence: string; evidence_type: string; error: string }>>({});

const statuses: ApplicationStatus[] = [
    'draft', 'saved', 'ready', 'applied', 'assessment',
    'interview', 'offer', 'rejected', 'withdrawn',
];

const statusColor: Record<ApplicationStatus, string> = {
    draft: 'bg-slate-100 text-slate-600 ring-slate-200',
    saved: 'bg-slate-100 text-slate-600 ring-slate-200',
    ready: 'bg-blue-50 text-blue-700 ring-blue-200',
    applied: 'bg-indigo-50 text-indigo-700 ring-indigo-200',
    assessment: 'bg-purple-50 text-purple-700 ring-purple-200',
    interview: 'bg-amber-50 text-amber-700 ring-amber-200',
    offer: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
    rejected: 'bg-red-50 text-red-700 ring-red-200',
    withdrawn: 'bg-slate-100 text-slate-500 ring-slate-200',
};

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const result = await listApplications({
            status: statusFilter.value || undefined,
            q: q.value || undefined,
            page: page.value,
            per_page: 15,
        });
        applications.value = result.data;
        lastPage.value = result.last_page;
        total.value = result.total;
    } catch {
        error.value = 'Failed to load applications.';
    } finally {
        loading.value = false;
    }
}

function applyFilters(): void {
    page.value = 1;
    load();
}

function goTo(p: number): void {
    if (p < 1 || p > lastPage.value) return;
    page.value = p;
    load();
}

async function changeStatus(app: Application, status: ApplicationStatus): Promise<void> {
    updating.value = app.id;
    try {
        const updated = await updateApplicationStatus(app.id, status);
        const idx = applications.value.findIndex((a) => a.id === app.id);
        if (idx !== -1) applications.value[idx] = updated;
    } catch {
        error.value = 'Failed to update status.';
    } finally {
        updating.value = null;
    }
}

async function remove(id: number): Promise<void> {
    if (!confirm('Delete this application?')) return;
    try {
        await deleteApplication(id);
        applications.value = applications.value.filter((a) => a.id !== id);
        total.value = Math.max(0, total.value - 1);
    } catch {
        error.value = 'Failed to delete application.';
    }
}

// Lifecycle
function startEditLifecycle(app: Application): void {
    editingLifecycle.value = app.id;
    lifecycleForm.value = {
        follow_up_date: app.follow_up_date ?? '',
        reminder_at: app.reminder_at ? new Date(app.reminder_at).toISOString().slice(0, 16) : '',
        interview_notes: app.interview_notes ?? '',
    };
}

async function saveLifecycle(app: Application): Promise<void> {
    try {
        const updated = await updateApplication(app.id, {
            follow_up_date: lifecycleForm.value.follow_up_date || null,
            reminder_at: lifecycleForm.value.reminder_at || null,
            interview_notes: lifecycleForm.value.interview_notes || null,
        } as any);
        const idx = applications.value.findIndex((a) => a.id === app.id);
        if (idx !== -1) applications.value[idx] = updated;
        editingLifecycle.value = null;
    } catch {
        error.value = 'Failed to save lifecycle.';
    }
}

async function startEditMaterials(app: Application): Promise<void> {
    editingMaterials.value = app.id;
    materialForm.value = {
        cover_letter: app.cover_letter ?? '',
        notes: app.notes ?? '',
        resume_id: app.resume_id ?? null,
        interview_date: app.interview_date ? new Date(app.interview_date).toISOString().slice(0, 16) : '',
    };
}

async function saveMaterials(app: Application): Promise<void> {
    try {
        const updated = await updateApplication(app.id, {
            cover_letter: materialForm.value.cover_letter || null,
            notes: materialForm.value.notes || null,
            resume_id: materialForm.value.resume_id,
            interview_date: materialForm.value.interview_date || null,
        } as any);
        const idx = applications.value.findIndex((a) => a.id === app.id);
        if (idx !== -1) applications.value[idx] = updated;
        editingMaterials.value = null;
    } catch {
        error.value = 'Failed to save application materials.';
    }
}

function isOverdue(app: Application): boolean {
    if (!app.follow_up_date) return false;
    return new Date(app.follow_up_date) < new Date(new Date().toDateString());
}

// Preparation (materials)
async function handlePrepare(app: Application): Promise<void> {
    preparing.value = app.id;
    try {
        const prep = await prepareApplication(app.id);
        preparations.value = { ...preparations.value, [app.id]: prep };
        expanded.value = app.id;
    } catch {
        error.value = 'Failed to prepare application.';
    } finally {
        preparing.value = null;
    }
}

async function loadReadiness(app: Application): Promise<void> {
    readinessLoading.value = app.id;
    readinessError.value = { ...readinessError.value, [app.id]: '' };
    try {
        const r = await getApplicationReadiness(app.id);
        readiness.value = { ...readiness.value, [app.id]: r.readiness };
    } catch {
        readinessError.value = { ...readinessError.value, [app.id]: 'Failed to load readiness.' };
    } finally {
        readinessLoading.value = null;
    }
}

async function loadWorkflow(app: Application): Promise<void> {
    workflowLoading.value = app.id;
    try {
        const r = await getApplicationWorkflow(app.id);
        workflow.value = { ...workflow.value, [app.id]: r.workflow };
    } catch {
        // non-fatal
    } finally {
        workflowLoading.value = null;
    }
}

function ensureExecutionConfirm(id: number): void {
    if (!executionConfirm.value[id]) {
        executionConfirm.value = {
            ...executionConfirm.value,
            [id]: { explicit: false, outcome: 'awaiting_user_action', evidence: '', evidence_type: 'user_reported_note', error: '' },
        };
    }
}

async function loadExecution(app: Application): Promise<void> {
    executionLoading.value = app.id;
    executionError.value = { ...executionError.value, [app.id]: '' };
    try {
        const r = await getExecution(app.id);
        executions.value = { ...executions.value, [app.id]: r.execution };
        ensureExecutionConfirm(app.id);
    } catch {
        executionError.value = { ...executionError.value, [app.id]: 'Failed to load execution assistance.' };
    } finally {
        executionLoading.value = null;
    }
}

async function startExecution(app: Application): Promise<void> {
    executionLoading.value = app.id;
    executionError.value = { ...executionError.value, [app.id]: '' };
    try {
        const r = await prepareExecution(app.id);
        executions.value = { ...executions.value, [app.id]: r.execution };
        ensureExecutionConfirm(app.id);
    } catch (e: any) {
        executionError.value = { ...executionError.value, [app.id]: e?.response?.data?.message || 'Failed to prepare execution assistance.' };
    } finally {
        executionLoading.value = null;
    }
}

async function saveExecutionReview(app: Application): Promise<void> {
    const exec = executions.value[app.id];
    if (!exec) return;
    executionLoading.value = app.id;
    executionError.value = { ...executionError.value, [app.id]: '' };
    try {
        const r = await reviewExecution(app.id, {
            field_mapping: exec.field_mapping as any,
            manual_notes: exec.manual_notes ?? null,
        });
        executions.value = { ...executions.value, [app.id]: r.execution };
    } catch {
        executionError.value = { ...executionError.value, [app.id]: 'Failed to save reviewed mapping.' };
    } finally {
        executionLoading.value = null;
    }
}

async function submitExecutionConfirm(app: Application): Promise<void> {
    ensureExecutionConfirm(app.id);
    const c = executionConfirm.value[app.id];
    executionLoading.value = app.id;
    executionError.value = { ...executionError.value, [app.id]: '' };
    try {
        const r = await confirmExecution(app.id, {
            explicit_user_confirmation: !!c.explicit,
            outcome: c.outcome,
            evidence: c.evidence || null,
            evidence_type: c.evidence_type || null,
            error: c.error || null,
        });
        executions.value = { ...executions.value, [app.id]: r.execution };
    } catch (e: any) {
        executionError.value = { ...executionError.value, [app.id]: e?.response?.data?.message || 'Failed to record confirmation.' };
    } finally {
        executionLoading.value = null;
    }
}

function auditEventLabel(event: string): string {
    const map: Record<string, string> = {
        prepared: 'Prepared',
        analyzed: 'Analyzed',
        reviewed: 'Reviewed',
        saved: 'Saved',
        awaiting_user_action: 'Awaiting user action',
        failed: 'Failed',
        unknown: 'Unknown',
        submitted_confirmed: 'Submitted (confirmed, user-reported)',
    };
    return map[event] ?? event;
}

function auditOutcomeClass(event: string): string {
    if (event === 'submitted_confirmed') return 'text-emerald-700';
    if (event === 'failed') return 'text-red-700';
    if (event === 'unknown') return 'text-slate-600';
    return 'text-slate-700';
}

function executionStatusLabel(status: string): string {
    const map: Record<string, string> = {
        prepared: 'Prepared',
        awaiting_user_action: 'Awaiting user action',
        submitted_confirmed: 'Submitted (confirmed)',
        failed: 'Failed',
        unknown: 'Unknown',
    };
    return map[status] ?? status;
}

function executionStatusClass(status: string): string {
    const map: Record<string, string> = {
        prepared: 'bg-blue-50 text-blue-700 ring-blue-200',
        awaiting_user_action: 'bg-amber-50 text-amber-800 ring-amber-200',
        submitted_confirmed: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        failed: 'bg-red-50 text-red-700 ring-red-200',
        unknown: 'bg-slate-50 text-slate-600 ring-slate-200',
    };
    return map[status] ?? map.unknown;
}

function mappingEntries(exec: ExecutionState): Array<{ key: string; item: any }> {
    const m = exec.field_mapping ?? {};
    return Object.keys(m).map((key) => ({ key, item: (m as any)[key] }));
}

function ensureMappingItem(exec: ExecutionState, key: string): any {
    if (!exec.field_mapping) exec.field_mapping = {};
    const m: any = exec.field_mapping as any;
    if (!m[key] || typeof m[key] !== 'object') {
        m[key] = { proposed_value: m[key] ?? null, source: 'user_edited', confidence: 'user_edited', editable: true, note: null };
    }
    return m[key];
}

function workflowActionLabel(action: string): string {
    const map: Record<string, string> = {
        track: 'Track',
        prepare: 'Prepare',
        export: 'Export',
        interview_prep: 'Generate interview prep',
        follow_up: 'Generate follow-up',
        external_apply: 'Mark applied',
    };
    return map[action] ?? action;
}

async function runWorkflowAction(app: Application, step: { action?: string | null }): Promise<void> {
    if (!step.action) return;
    try {
        if (step.action === 'track') {
            await createApplication({ job_listing_id: app.job_listing_id, status: 'draft' }).catch(() => {});
        } else if (step.action === 'prepare') {
            await handlePrepare(app);
        } else if (step.action === 'interview_prep') {
            await handleGenerateInterview(app);
        } else if (step.action === 'follow_up') {
            await handleGenerateFollowUp(app);
        } else if (step.action === 'external_apply') {
            if (confirm('Mark this application as applied? (You must have applied on the external site manually.)')) {
                await changeStatus(app, 'applied');
            }
        } else if (step.action === 'export') {
            // Export endpoints open in new tab; trigger cover letter PDF
            window.open(`/api/v1/applications/${app.id}/export/cover-letter/pdf`, '_blank', 'noopener');
        }
        await loadWorkflow(app);
        await loadReadiness(app);
    } catch {
        error.value = 'Action failed.';
    }
}



function workflowStageLabel(stage: string): string {
    const map: Record<string, string> = {
        job_discovered: 'Job discovered',
        match_assessed: 'Matching assessed',
        readiness_checked: 'Readiness checked',
        resume_available: 'Resume needed',
        resume_analyzed: 'Resume analysis needed',
        application_created: 'Track application',
        readiness_complete: 'Readiness complete',
        preparation_done: 'Preparation needed',
        cover_letter_ready: 'Cover letter needed',
        documents_exported: 'Documents',
        reviewed: 'Review & confirm',
        applied_externally: 'Apply externally (manual)',
        interview_prep: 'Interview prep (optional)',
        follow_up: 'Follow-up (optional)',
        complete: 'Workflow complete',
    };
    return map[stage] ?? stage;
}

async function toggleReadinessItem(app: Application, item: { id: string; completed?: boolean }): Promise<void> {
    const current = readiness.value[app.id];
    if (!current) return;
    const updated = current.checklist.map((c) =>
        c.id === item.id ? { ...c, completed: !c.completed } : c
    );
    readiness.value = { ...readiness.value, [app.id]: { ...current, checklist: updated } };
    try {
        const completedIds = updated.filter((c) => c.completed).map((c) => c.id);
        await updateReadinessProgress(app.id, completedIds);
    } catch {
        readinessError.value = { ...readinessError.value, [app.id]: 'Failed to save progress.' };
    }
    await loadWorkflow(app);
}

function readinessStatusLabel(status: string): string {
    const map: Record<string, string> = {
        ready: 'Ready',
        ready_with_warnings: 'Ready with warnings',
        needs_preparation: 'Needs preparation',
        unknown_insufficient_evidence: 'Unknown / insufficient evidence',
    };
    return map[status] ?? status;
}

function readinessStatusClass(status: string): string {
    const map: Record<string, string> = {
        ready: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        ready_with_warnings: 'bg-amber-50 text-amber-800 ring-amber-200',
        needs_preparation: 'bg-red-50 text-red-700 ring-red-200',
        unknown_insufficient_evidence: 'bg-slate-50 text-slate-600 ring-slate-200',
    };
    return map[status] ?? map.unknown_insufficient_evidence;
}

async function handleRegenerate(app: Application): Promise<void> {
    if (!confirm('Regenerate preparation? Unsaved edits will be lost.')) return;
    preparing.value = app.id;
    try {
        const prep = await regeneratePreparation(app.id);
        preparations.value = { ...preparations.value, [app.id]: prep };
    } catch {
        error.value = 'Failed to regenerate.';
    } finally {
        preparing.value = null;
    }
}

// Interview prep
async function handleGenerateInterview(app: Application): Promise<void> {
    generatingInterview.value = app.id;
    try {
        const prep = await generateInterviewPrep(app.id);
        interviewPreps.value = { ...interviewPreps.value, [app.id]: prep };
        expanded.value = app.id;
    } catch {
        error.value = 'Failed to generate interview prep.';
    } finally {
        generatingInterview.value = null;
    }
}

// Follow-up draft
async function handleGenerateFollowUp(app: Application): Promise<void> {
    generatingFollowUp.value = app.id;
    try {
        const draft = await generateFollowUp(app.id);
        followUps.value = { ...followUps.value, [app.id]: draft };
        expanded.value = app.id;
    } catch {
        error.value = 'Failed to generate follow-up.';
    } finally {
        generatingFollowUp.value = null;
    }
}

async function saveFollowUpDraft(app: Application): Promise<void> {
    const draft = followUps.value[app.id];
    if (!draft) return;
    try {
        const updated = await saveFollowUp(app.id, { subject: draft.subject, body: draft.body });
        followUps.value = { ...followUps.value, [app.id]: updated };
    } catch {
        error.value = 'Failed to save follow-up.';
    }
}

async function loadMaterials(app: Application): Promise<void> {
    try {
        const prep = await fetchPreparation(app.id);
        if (prep) preparations.value = { ...preparations.value, [app.id]: prep };
    } catch {
        // No saved preparation yet.
    }
    try {
        const prep = await fetchInterviewPrep(app.id);
        if (prep) interviewPreps.value = { ...interviewPreps.value, [app.id]: prep };
    } catch {
        // No saved interview preparation yet.
    }
    try {
        const draft = await fetchFollowUp(app.id);
        if (draft) followUps.value = { ...followUps.value, [app.id]: draft };
    } catch {
        // No saved follow-up draft yet.
    }
}

async function toggleExpanded(app: Application): Promise<void> {
    if (expanded.value === app.id) {
        expanded.value = null;
        return;
    }
    expanded.value = app.id;
    await loadMaterials(app);
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Applications"
            description="Track every application, its status, and timeline."
        />

        <!-- Filters -->
        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <input
                    v-model="q"
                    type="search"
                    placeholder="Search by job or company…"
                    class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    @keyup.enter="applyFilters"
                />
                <select v-model="statusFilter" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">All statuses</option>
                    <option v-for="s in statuses" :key="s" :value="s">{{ s }}</option>
                </select>
                <div class="flex gap-2">
                    <button
                        type="button"
                        class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400"
                        @click="applyFilters"
                    >
                        Search
                    </button>
                </div>
            </div>
        </section>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading applications…</p>
        </div>

        <div v-else-if="applications.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No applications yet</p>
            <p class="mt-1 text-sm text-slate-500">
                Create an application from a job in Discover Jobs.
            </p>
        </div>

        <div v-else class="space-y-4">
            <div class="text-sm text-slate-500">{{ total }} application{{ total === 1 ? '' : 's' }}</div>

            <article
                v-for="app in applications"
                :key="app.id"
                class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"
            >
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0">
                        <h3 class="text-base font-semibold text-slate-900">
                            {{ app.job_listing?.title ?? 'Application' }}
                        </h3>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ app.job_listing?.company_name }}
                            <span v-if="app.job_listing?.location" class="text-slate-400">
                                · {{ app.job_listing.location }}
                            </span>
                        </p>
                        <div class="mt-2 flex flex-wrap items-center gap-2 text-xs">
                            <span
                                class="rounded-full px-2 py-0.5 font-medium ring-1 ring-inset"
                                :class="statusColor[app.status]"
                            >
                                {{ app.status }}
                            </span>
                            <span v-if="isOverdue(app)" class="rounded-full bg-red-50 px-2 py-0.5 font-medium text-red-700 ring-1 ring-inset ring-red-200">
                                Overdue follow-up
                            </span>
                            <span v-if="app.follow_up_date" class="text-slate-500">
                                Follow up {{ app.follow_up_date }}
                            </span>
                            <span v-if="app.interview_date" class="text-slate-500">
                                Interview {{ new Date(app.interview_date).toLocaleString() }}
                            </span>
                        </div>
                    </div>
                    <div class="flex shrink-0 flex-wrap items-center gap-2">
                        <select
                            :value="app.status"
                            :disabled="updating === app.id"
                            class="rounded-lg border-slate-300 text-xs shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                            @change="changeStatus(app, ($event.target as HTMLSelectElement).value as ApplicationStatus)"
                        >
                            <option v-for="s in statuses" :key="s" :value="s">{{ s }}</option>
                        </select>
                        <button
                            type="button"
                            class="text-xs text-indigo-600 hover:text-indigo-800 disabled:opacity-50"
                            :disabled="preparing === app.id"
                            @click="handlePrepare(app)"
                        >
                            {{ preparing === app.id ? 'Preparing…' : 'Prepare' }}
                        </button>
                        <button
                            type="button"
                            class="text-xs text-indigo-600 hover:text-indigo-800 disabled:opacity-50"
                            :disabled="generatingInterview === app.id"
                            @click="handleGenerateInterview(app)"
                        >
                            {{ generatingInterview === app.id ? 'Generating…' : 'Interview prep' }}
                        </button>
                        <button
                            type="button"
                            class="text-xs text-indigo-600 hover:text-indigo-800 disabled:opacity-50"
                            :disabled="generatingFollowUp === app.id"
                            @click="handleGenerateFollowUp(app)"
                        >
                            {{ generatingFollowUp === app.id ? 'Generating…' : 'Follow-up' }}
                        </button>
                        <button
                            type="button"
                            class="text-xs text-slate-500 hover:text-slate-800"
                            @click="toggleExpanded(app)"
                        >
                            {{ expanded === app.id ? 'Hide' : 'Details' }}
                        </button>
                        <button
                            type="button"
                            class="text-xs text-slate-500 hover:text-slate-800"
                            @click="startEditMaterials(app)"
                        >
                            Materials
                        </button>
                        <button
                            type="button"
                            class="text-xs text-slate-500 hover:text-slate-800"
                            @click="startEditLifecycle(app)"
                        >
                            Lifecycle
                        </button>
                        <button type="button" class="text-xs text-red-500 hover:text-red-700" @click="remove(app.id)">
                            Delete
                        </button>
                    </div>
                </div>

                <!-- Lifecycle editor -->
                <div v-if="editingLifecycle === app.id" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-4">
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <div>
                            <label class="block text-xs font-medium text-slate-700">Follow-up date</label>
                            <input v-model="lifecycleForm.follow_up_date" type="date" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        </div>
                        <div>
                            <label class="block text-xs font-medium text-slate-700">Reminder</label>
                            <input v-model="lifecycleForm.reminder_at" type="datetime-local" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        </div>
                        <div class="sm:col-span-2">
                            <label class="block text-xs font-medium text-slate-700">Interview notes</label>
                            <textarea v-model="lifecycleForm.interview_notes" rows="2" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                        </div>
                    </div>
                    <div class="mt-3 flex justify-end gap-2">
                        <button type="button" class="rounded-lg px-3 py-1.5 text-sm text-slate-600 hover:bg-slate-100" @click="editingLifecycle = null">
                            Cancel
                        </button>
                        <button type="button" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-sm font-semibold text-slate-900 hover:bg-emerald-400" @click="saveLifecycle(app)">
                            Save
                        </button>
                    </div>
                </div>

                <!-- Materials editor -->
                <div v-if="editingMaterials === app.id" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-4">
                    <div class="grid grid-cols-1 gap-3">
                        <div>
                            <label class="block text-xs font-medium text-slate-700">Cover letter</label>
                            <textarea v-model="materialForm.cover_letter" rows="4" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                        </div>
                        <div>
                            <label class="block text-xs font-medium text-slate-700">Notes</label>
                            <textarea v-model="materialForm.notes" rows="2" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                        </div>
                        <div>
                            <label class="block text-xs font-medium text-slate-700">Interview date</label>
                            <input v-model="materialForm.interview_date" type="datetime-local" class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        </div>
                    </div>
                    <div class="mt-3 flex justify-end gap-2">
                        <button type="button" class="rounded-lg px-3 py-1.5 text-sm text-slate-600 hover:bg-slate-100" @click="editingMaterials = null">
                            Cancel
                        </button>
                        <button type="button" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-sm font-semibold text-slate-900 hover:bg-emerald-400" @click="saveMaterials(app)">
                            Save materials
                        </button>
                    </div>
                </div>

                <!-- Expanded details -->
                <div v-if="expanded === app.id" class="mt-4 border-t border-slate-100 pt-4 space-y-3">
                    <div v-if="app.cover_letter">
                        <p class="text-xs font-medium text-slate-700">Cover letter</p>
                        <p class="mt-1 whitespace-pre-line text-sm text-slate-600">{{ app.cover_letter }}</p>
                    </div>
                    <div v-if="app.notes">
                        <p class="text-xs font-medium text-slate-700">Notes</p>
                        <p class="mt-1 whitespace-pre-line text-sm text-slate-600">{{ app.notes }}</p>
                    </div>
                    <div v-if="app.resume">
                        <p class="text-xs font-medium text-slate-700">Resume</p>
                        <p class="mt-1 text-sm text-slate-600">{{ app.resume.original_name }}</p>
                    </div>

                    <!-- Unified application workflow panel -->
                    <div class="rounded-lg border border-indigo-200 bg-indigo-50 p-3">
                        <div class="flex items-center justify-between gap-2">
                            <p class="text-xs font-medium text-indigo-700">Application workflow (guided)</p>
                            <button type="button" class="text-xs text-indigo-600 hover:text-indigo-800 disabled:opacity-50" :disabled="workflowLoading === app.id" @click="loadWorkflow(app)">
                                {{ workflowLoading === app.id ? 'Loading…' : (workflow[app.id] ? 'Refresh' : 'Load workflow') }}
                            </button>
                        </div>
                        <div v-if="workflow[app.id]" class="mt-2">
                            <p class="text-xs text-slate-700">
                                Current stage: <span class="font-semibold">{{ workflowStageLabel(workflow[app.id].current_stage) }}</span>
                                · {{ workflow[app.id].completed_count }}/{{ workflow[app.id].total_count }} steps
                            </p>
                            <div class="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-indigo-100">
                                <div class="h-full bg-indigo-500 transition-all" :style="{ width: (workflow[app.id].completed_count / workflow[app.id].total_count * 100) + '%' }"></div>
                            </div>
                            <div v-if="workflow[app.id].pending_actions.length" class="mt-2">
                                <p class="text-xs font-medium text-slate-700">Pending actions</p>
                                <ul class="mt-1 space-y-0.5 text-xs text-slate-600">
                                    <li v-for="a in workflow[app.id].pending_actions" :key="a.key">• {{ a.label }} <span v-if="a.reason" class="text-slate-500">— {{ a.reason }}</span></li>
                                </ul>
                            </div>
                            <details class="mt-2">
                                <summary class="cursor-pointer text-xs text-indigo-700">All steps</summary>
                                <ul class="mt-1 space-y-0.5 text-xs text-slate-600">
                                    <li v-for="s in workflow[app.id].steps" :key="s.key" class="flex items-center justify-between gap-2">
                                        <span>
                                            <span :class="s.completed ? 'text-emerald-700' : s.optional ? 'text-slate-400' : 'text-slate-500'">{{ s.completed ? '✓' : s.optional ? '○' : '•' }}</span>
                                            {{ s.label }}
                                            <span class="ml-1 rounded-full px-1.5 py-0.5 text-[10px] font-medium ring-1 ring-inset" :class="s.completed ? 'bg-emerald-50 text-emerald-700 ring-emerald-200' : s.optional ? 'bg-slate-50 text-slate-500 ring-slate-200' : 'bg-amber-50 text-amber-800 ring-amber-200'">
                                                {{ s.status ?? (s.completed ? 'completed' : s.optional ? 'optional' : 'pending') }}
                                            </span>
                                            <span v-if="s.reason" class="text-slate-400"> — {{ s.reason }}</span>
                                        </span>
                                        <button
                                            v-if="!s.completed && s.action"
                                            type="button"
                                            class="shrink-0 rounded-md border border-indigo-300 bg-white px-2 py-0.5 text-[11px] font-medium text-indigo-700 hover:bg-indigo-50"
                                            @click="runWorkflowAction(app, s)"
                                        >
                                            {{ workflowActionLabel(s.action) }}
                                        </button>
                                    </li>
                                </ul>
                            </details>
                            <div class="mt-2 flex flex-wrap gap-2 text-[11px] text-slate-600">
                                <span>Documents: cover letter {{ workflow[app.id].prepared_documents.cover_letter ? '✓' : '○' }}, resume export {{ workflow[app.id].prepared_documents.resume_export ? '✓' : '○' }}, interview prep {{ workflow[app.id].prepared_documents.interview_prep ? '✓' : '○' }}, follow-up {{ workflow[app.id].prepared_documents.follow_up ? '✓' : '○' }}</span>
                            </div>
                            <p class="mt-2 text-[11px] text-slate-500">{{ workflow[app.id].disclaimer }}</p>
                            <p class="mt-1 text-[11px] font-medium text-amber-700">External application is always manual — ApplyMate never submits automatically.</p>
                        </div>
                    </div>

                    <!-- Readiness / pre-apply checklist panel -->
                    <div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                        <div class="flex items-center justify-between gap-2">
                            <p class="text-xs font-medium text-slate-700">Application readiness (pre-apply checklist)</p>
                            <button type="button" class="text-xs text-indigo-600 hover:text-indigo-800 disabled:opacity-50" :disabled="readinessLoading === app.id" @click="loadReadiness(app)">
                                {{ readinessLoading === app.id ? 'Loading…' : (readiness[app.id] ? 'Refresh' : 'Load readiness') }}
                            </button>
                        </div>
                        <p v-if="readinessError[app.id]" class="mt-1 text-xs text-red-700">{{ readinessError[app.id] }}</p>
                        <div v-if="readiness[app.id]" class="mt-2">
                            <p class="text-xs">
                                <span class="rounded-full px-2 py-0.5 font-medium ring-1 ring-inset" :class="readinessStatusClass(readiness[app.id].readiness_status)">
                                    {{ readinessStatusLabel(readiness[app.id].readiness_status) }}
                                </span>
                                <span class="ml-2 text-slate-600">{{ readiness[app.id].completed_count }}/{{ readiness[app.id].total_count }} complete</span>
                            </p>
                            <p class="mt-1 text-xs text-slate-600">{{ readiness[app.id].summary }}</p>
                            <div class="mt-2 space-y-1.5">
                                <label v-for="item in readiness[app.id].checklist" :key="item.id" class="flex items-start gap-2 rounded-md border border-slate-200 bg-white p-2 text-xs">
                                    <input type="checkbox" class="mt-0.5 rounded border-slate-300" :checked="item.completed" @change="toggleReadinessItem(app, item)" />
                                    <div class="min-w-0 flex-1">
                                        <p class="font-medium text-slate-800">{{ item.label }}</p>
                                        <p v-if="item.reason" class="text-slate-600">{{ item.reason }}</p>
                                        <p v-if="item.evidence?.length" class="text-slate-500">{{ item.evidence.join(' ') }}</p>
                                    </div>
                                </label>
                            </div>
                            <p class="mt-2 text-[11px] text-slate-500">{{ readiness[app.id].disclaimer }}</p>
                        </div>
                    </div>

                    <!-- Preparation panel -->
                    <div v-if="preparations[app.id]" class="rounded-lg border border-indigo-100 bg-indigo-50 p-3">
                        <p class="text-xs font-medium text-indigo-700">AI preparation (draft)</p>
                        <p v-if="preparations[app.id].content?.is_mock_draft" class="mt-1 text-xs font-medium text-amber-700">
                            Mock-generated draft — no external AI used. Review and replace with your own details.
                        </p>
                        <p v-if="preparations[app.id].content?.summary" class="mt-1 text-sm text-slate-700">
                            {{ preparations[app.id].content.summary }}
                        </p>
                        <div v-if="preparations[app.id].content?.cover_letter" class="mt-2">
                            <p class="text-xs font-medium text-slate-700">Cover letter</p>
                            <p class="mt-1 whitespace-pre-line text-xs text-slate-600">{{ preparations[app.id].content.cover_letter }}</p>
                        </div>
                        <div v-if="preparations[app.id].content?.missing_info?.length" class="mt-2">
                            <p class="text-xs font-medium text-amber-700">Missing info</p>
                            <ul class="mt-1 list-disc pl-5 text-xs text-slate-600">
                                <li v-for="(m, i) in preparations[app.id].content.missing_info" :key="i">{{ m }}</li>
                            </ul>
                        </div>
                        <div class="mt-2 flex flex-wrap gap-2">
                            <a :href="`/api/v1/applications/${app.id}/export/cover-letter/pdf`" class="text-xs text-indigo-600 hover:text-indigo-800" target="_blank" rel="noopener">Cover letter PDF</a>
                            <a :href="`/api/v1/applications/${app.id}/export/cover-letter/docx`" class="text-xs text-indigo-600 hover:text-indigo-800" target="_blank" rel="noopener">Cover letter DOCX</a>
                            <a :href="`/api/v1/applications/${app.id}/export/resume/docx`" class="text-xs text-indigo-600 hover:text-indigo-800" target="_blank" rel="noopener">Resume DOCX</a>
                            <button type="button" class="text-xs text-indigo-600 hover:text-indigo-800" @click="handleRegenerate(app)">Regenerate</button>
                        </div>
                    </div>

                    <!-- Interview prep panel -->
                    <div v-if="interviewPreps[app.id]" class="rounded-lg border border-purple-100 bg-purple-50 p-3">
                        <p class="text-xs font-medium text-purple-700">Interview prep (AI draft)</p>
                        <div v-if="interviewPreps[app.id].content?.questions?.length" class="mt-2 space-y-2">
                            <div v-for="(q, i) in interviewPreps[app.id].content.questions" :key="i" class="rounded border border-purple-100 bg-white p-2">
                                <p class="text-xs font-medium text-slate-800">{{ q.question }}</p>
                                <p v-if="q.suggested_answer" class="mt-1 text-xs text-slate-600">{{ q.suggested_answer }}</p>
                            </div>
                        </div>
                        <div v-if="interviewPreps[app.id].content?.missing_info?.length" class="mt-2">
                            <p class="text-xs font-medium text-amber-700">Missing info</p>
                            <ul class="mt-1 list-disc pl-5 text-xs text-slate-600">
                                <li v-for="(m, i) in interviewPreps[app.id].content.missing_info" :key="i">{{ m }}</li>
                            </ul>
                        </div>
                    </div>

                    <!-- Follow-up draft panel -->
                    <div v-if="followUps[app.id]" class="rounded-lg border border-blue-100 bg-blue-50 p-3">
                        <p class="text-xs font-medium text-blue-700">Follow-up email (draft)</p>
                        <div class="mt-2">
                            <label class="block text-xs font-medium text-slate-700">Subject</label>
                            <input v-model="followUps[app.id].subject" type="text" class="mt-1 block w-full rounded-lg border-slate-300 text-xs shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        </div>
                        <div class="mt-2">
                            <label class="block text-xs font-medium text-slate-700">Body</label>
                            <textarea v-model="followUps[app.id].body" rows="4" class="mt-1 block w-full rounded-lg border-slate-300 text-xs shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                        </div>
                        <div class="mt-2 flex gap-2">
                            <button type="button" class="rounded-lg bg-emerald-500 px-3 py-1 text-xs font-semibold text-slate-900 hover:bg-emerald-400" @click="saveFollowUpDraft(app)">
                                Save draft
                            </button>
                            <button type="button" class="text-xs text-indigo-600 hover:text-indigo-800" @click="handleGenerateFollowUp(app)">
                                Regenerate
                            </button>
                        </div>
                    </div>

                    <!-- Execution assistant (guided, manual-only, no auto-submit) -->
                    <div class="rounded-lg border border-amber-200 bg-amber-50 p-3">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                            <p class="text-xs font-medium text-amber-800">Application execution assistant (guided)</p>
                            <div class="flex gap-2">
                                <button type="button" class="text-xs text-indigo-700 hover:text-indigo-900 disabled:opacity-50" :disabled="executionLoading === app.id" @click="loadExecution(app)">
                                    {{ executionLoading === app.id ? 'Loading…' : (executions[app.id] ? 'Refresh' : 'Load') }}
                                </button>
                                <button type="button" class="rounded-md border border-indigo-300 bg-white px-2 py-0.5 text-[11px] font-medium text-indigo-700 hover:bg-indigo-50 disabled:opacity-50" :disabled="executionLoading === app.id" @click="startExecution(app)">
                                    {{ executions[app.id] ? 'Re-prepare' : 'Start assistance' }}
                                </button>
                            </div>
                        </div>
                        <p class="mt-1 text-[11px] text-amber-900">ApplyMate never submits applications automatically. Complete CAPTCHA/Cloudflare/login/anti-bot checks manually, review all values, and submit on the external site yourself. Never fabricate answers or eligibility.</p>
                        <p v-if="executionError[app.id]" class="mt-1 text-xs text-red-700">{{ executionError[app.id] }}</p>

                        <div v-if="executions[app.id]" class="mt-2 space-y-2">
                            <p class="text-xs">
                                Status:
                                <span class="rounded-full px-2 py-0.5 font-medium ring-1 ring-inset" :class="executionStatusClass(executions[app.id].execution_status)">
                                    {{ executionStatusLabel(executions[app.id].execution_status) }}
                                </span>
                            </p>
                            <p v-if="safeExternalUrl(executions[app.id].apply_url)" class="break-all text-xs text-slate-700">
                                Apply URL: <a :href="safeExternalUrl(executions[app.id].apply_url) ?? undefined" target="_blank" rel="noopener noreferrer" class="text-indigo-700 underline">Open external application ↗</a>
                            </p>
                            <p v-else class="text-xs text-slate-600">No safe external apply URL available.</p>

                            <div v-if="executions[app.id].warnings?.length" class="text-xs text-amber-800">
                                <p class="font-medium">Warnings</p>
                                <ul class="mt-0.5 list-disc pl-4"><li v-for="(w, i) in executions[app.id].warnings" :key="`ew-${i}`">{{ w }}</li></ul>
                            </div>
                            <div v-if="executions[app.id].errors?.length" class="text-xs text-red-700">
                                <p class="font-medium">Errors / notices</p>
                                <ul class="mt-0.5 list-disc pl-4"><li v-for="(e, i) in executions[app.id].errors" :key="`ee-${i}`">{{ e }}</li></ul>
                            </div>
                            <div v-if="executions[app.id].manual_actions_required?.length" class="text-xs text-slate-700">
                                <p class="font-medium">Manual actions required</p>
                                <ul class="mt-0.5 list-disc pl-4"><li v-for="(m, i) in executions[app.id].manual_actions_required" :key="`em-${i}`">{{ m }}</li></ul>
                            </div>
                            <div v-if="executions[app.id].form_analysis?.blockers?.length" class="text-xs text-red-700">
                                <p class="font-medium">Detected blockers (manual only)</p>
                                <ul class="mt-0.5 list-disc pl-4"><li v-for="(b, i) in executions[app.id].form_analysis?.blockers" :key="`eb-${i}`">{{ b }}</li></ul>
                            </div>
                            <div v-if="executions[app.id].form_analysis?.fields?.length" class="text-xs text-slate-700">
                                <p class="font-medium">Detected form fields (read-only analysis)</p>
                                <ul class="mt-0.5 max-h-32 overflow-auto list-disc pl-4">
                                    <li v-for="(f, i) in executions[app.id].form_analysis?.fields" :key="`ef-${i}`">
                                        {{ f.label || f.name || f.id || f.type }} <span class="text-slate-500">({{ f.type }}{{ f.required ? ', required' : '' }})</span>
                                    </li>
                                </ul>
                            </div>

                            <!-- Field mapping review/edit -->
                            <details class="rounded border border-slate-200 bg-white p-2">
                                <summary class="cursor-pointer text-xs font-medium text-slate-800">Field mapping (review & edit before use)</summary>
                                <p class="mt-1 text-[11px] text-slate-500">Proposed values come from your existing records. Edit as needed; sensitive/uncertain fields must be completed manually. No values are fabricated.</p>
                                <div class="mt-2 space-y-2">
                                    <div v-for="entry in mappingEntries(executions[app.id])" :key="entry.key" class="rounded border border-slate-100 p-2">
                                        <label class="block text-[11px] font-medium text-slate-700">{{ entry.key }}</label>
                                        <input
                                            :value="(ensureMappingItem(executions[app.id], entry.key).proposed_value ?? '')"
                                            @input="ensureMappingItem(executions[app.id], entry.key).proposed_value = (($event.target as HTMLInputElement).value || null)"
                                            type="text"
                                            class="mt-0.5 block w-full rounded border-slate-300 text-xs"
                                            placeholder="(manual / none)"
                                        />
                                        <p class="mt-0.5 text-[10px] text-slate-500">
                                            Source: {{ ensureMappingItem(executions[app.id], entry.key).source || 'unknown' }}
                                            · {{ ensureMappingItem(executions[app.id], entry.key).confidence || 'unknown' }}
                                            <span v-if="ensureMappingItem(executions[app.id], entry.key).note"> — {{ ensureMappingItem(executions[app.id], entry.key).note }}</span>
                                        </p>
                                    </div>
                                </div>
                                <div class="mt-2 flex gap-2">
                                    <button type="button" class="rounded-md bg-slate-800 px-2 py-1 text-xs font-medium text-white hover:bg-slate-700 disabled:opacity-50" :disabled="executionLoading === app.id" @click="saveExecutionReview(app)">Save reviewed mapping</button>
                                </div>
                            </details>

                            <!-- Explicit confirmation (submission evidence required for confirmed status) -->
                            <div class="rounded border border-slate-200 bg-white p-2">
                                <p class="text-xs font-medium text-slate-800">Record execution outcome (explicit confirmation)</p>
                                <p class="mt-0.5 text-[11px] text-slate-500">Submission can be marked confirmed only with explicit confirmation and actual evidence. This does not auto-update application status.</p>
                                <div v-if="executionConfirm[app.id]" class="mt-2 space-y-2">
                                    <label class="flex items-start gap-2 text-xs text-slate-700">
                                        <input v-model="executionConfirm[app.id].explicit" type="checkbox" class="mt-0.5 rounded border-slate-300" />
                                        <span>I explicitly confirm this outcome. I understand ApplyMate did not and will not submit automatically.</span>
                                    </label>
                                    <div>
                                        <label class="block text-[11px] font-medium text-slate-700">Outcome</label>
                                        <select v-model="executionConfirm[app.id].outcome" class="mt-0.5 rounded border-slate-300 text-xs">
                                            <option value="awaiting_user_action">Awaiting user action</option>
                                            <option value="submitted">Submitted (requires evidence)</option>
                                            <option value="failed">Failed</option>
                                            <option value="unknown">Unknown</option>
                                        </select>
                                    </div>
                                    <div>
                                        <label class="block text-[11px] font-medium text-slate-700">Evidence type (user-provided)</label>
                                        <select v-model="executionConfirm[app.id].evidence_type" class="mt-0.5 rounded border-slate-300 text-xs">
                                            <option value="user_reported_note">User-reported note</option>
                                            <option value="confirmation_message">Confirmation message</option>
                                            <option value="reference_number">Reference number</option>
                                            <option value="email_receipt">Email receipt (described)</option>
                                            <option value="other">Other</option>
                                        </select>
                                    </div>
                                    <div>
                                        <label class="block text-[11px] font-medium text-slate-700">Evidence / confirmation details</label>
                                        <textarea v-model="executionConfirm[app.id].evidence" rows="2" class="mt-0.5 block w-full rounded border-slate-300 text-xs" placeholder="e.g. confirmation message or reference (required to confirm submission). Do not include passwords or tokens."></textarea>
                                        <p class="mt-0.5 text-[10px] text-slate-500">Evidence is user-provided and not independently verified by ApplyMate.</p>
                                    </div>
                                    <div v-if="executionConfirm[app.id].outcome === 'failed'">
                                        <label class="block text-[11px] font-medium text-slate-700">Error details</label>
                                        <input v-model="executionConfirm[app.id].error" type="text" class="mt-0.5 block w-full rounded border-slate-300 text-xs" />
                                    </div>
                                    <button type="button" class="rounded-md bg-emerald-600 px-2 py-1 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50" :disabled="executionLoading === app.id" @click="submitExecutionConfirm(app)">Record outcome</button>
                                </div>
                            </div>

                            <!-- Evidence record (user-provided, unverified) -->
                            <div v-if="executions[app.id].evidence_record" class="rounded border border-emerald-200 bg-emerald-50 p-2">
                                <p class="text-xs font-medium text-emerald-800">Submission evidence (user-provided, not independently verified)</p>
                                <p class="mt-1 text-xs text-slate-700">Type: {{ executions[app.id].evidence_record?.type || 'user_reported_note' }}</p>
                                <p class="mt-0.5 text-xs text-slate-700">Confirmed at: {{ executions[app.id].evidence_record?.confirmed_at || '—' }} · By: {{ executions[app.id].evidence_record?.confirmed_by || 'user' }}</p>
                                <p v-if="executions[app.id].evidence_record?.description" class="mt-1 whitespace-pre-line text-xs text-slate-700">{{ executions[app.id].evidence_record?.description }}</p>
                            </div>

                            <!-- Execution audit history (append-only, chronological) -->
                            <div class="rounded border border-slate-200 bg-white p-2">
                                <p class="text-xs font-medium text-slate-800">Execution history & audit trail</p>
                                <p class="mt-0.5 text-[11px] text-slate-500">Chronological, append-only events. Outcomes are user-reported unless stated; submission evidence is not independently verified.</p>
                                <p v-if="!(executions[app.id].audit_history?.length)" class="mt-2 text-xs text-slate-500">No execution events recorded yet.</p>
                                <ul v-else class="mt-2 space-y-1">
                                    <li v-for="(ev, i) in executions[app.id].audit_history" :key="`${ev.event}-${ev.at}-${i}`" class="text-xs">
                                        <span class="font-medium" :class="auditOutcomeClass(ev.event)">{{ auditEventLabel(ev.event) }}</span>
                                        <span class="text-slate-500"> · {{ ev.at }} · {{ ev.actor || 'system' }}</span>
                                        <span v-if="ev.details?.status" class="text-slate-500"> · status: {{ ev.details.status }}</span>
                                        <span v-if="ev.details?.verification" class="text-slate-500"> · {{ ev.details.verification }}</span>
                                        <span v-if="ev.details?.reason" class="text-slate-500"> · {{ ev.details.reason }}</span>
                                    </li>
                                </ul>
                            </div>

                            <p class="text-[11px] text-slate-500">{{ executions[app.id].disclaimer }}</p>
                        </div>
                    </div>

                    <div v-if="app.status_histories && app.status_histories.length">
                        <p class="text-xs font-medium text-slate-700">Timeline</p>
                        <ul class="mt-1 space-y-1">
                            <li v-for="h in app.status_histories" :key="h.id" class="text-xs text-slate-500">
                                <span class="font-medium text-slate-700">{{ h.to_status }}</span>
                                <span v-if="h.from_status"> (from {{ h.from_status }})</span>
                                — {{ new Date(h.created_at).toLocaleString() }}
                                <span v-if="h.notes"> · {{ h.notes }}</span>
                            </li>
                        </ul>
                    </div>
                </div>
            </article>

            <nav v-if="lastPage > 1" class="flex items-center justify-center gap-2 pt-2">
                <button
                    type="button"
                    :disabled="page === 1"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm text-slate-700 disabled:opacity-40"
                    @click="goTo(page - 1)"
                >
                    Previous
                </button>
                <span class="text-sm text-slate-500">Page {{ page }} of {{ lastPage }}</span>
                <button
                    type="button"
                    :disabled="page === lastPage"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm text-slate-700 disabled:opacity-40"
                    @click="goTo(page + 1)"
                >
                    Next
                </button>
            </nav>
        </div>
    </div>
</template>
