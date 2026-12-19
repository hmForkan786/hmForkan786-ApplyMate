<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    EMAIL_CATEGORIES,
    emailService,
    type EmailCategory,
    type EmailConnection,
    type EmailMessage,
    type EmailStatus,
    type FollowUpDraft,
} from '@/services/email';

const status = ref<EmailStatus | null>(null);
const messages = ref<EmailMessage[]>([]);
const loading = ref(false);
const error = ref('');
const notice = ref('');
const callbackCode = ref('');
const callbackState = ref('');
const associationTargets = ref<Record<number, number>>({});
const draft = ref<FollowUpDraft | null>(null);

async function refresh(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        status.value = (await emailService.status()).data;
        const response = await emailService.messages();
        messages.value = response.data.messages;
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not load email status.';
    } finally {
        loading.value = false;
    }
}

async function connect(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const response = await emailService.authorize();
        window.location.href = response.data.url;
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not start Gmail authorization.';
        loading.value = false;
    }
}

async function completeCallback(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        await emailService.callback(callbackCode.value.trim(), callbackState.value.trim());
        callbackCode.value = '';
        callbackState.value = '';
        notice.value = 'Gmail account connected with read-only access.';
        await refresh();
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not complete Gmail authorization.';
    } finally {
        loading.value = false;
    }
}

async function sync(connection: EmailConnection): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const result = await emailService.sync(connection.id);
        notice.value = result.data.status + ': imported ' + result.data.imported + ', skipped ' + result.data.skipped + '.';
        await refresh();
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Synchronization failed.';
    } finally {
        loading.value = false;
    }
}

async function disconnect(connection: EmailConnection): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        await emailService.disconnect(connection.id);
        notice.value = 'Gmail account disconnected.';
        await refresh();
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Disconnect failed.';
    } finally {
        loading.value = false;
    }
}

async function correct(message: EmailMessage, category: EmailCategory): Promise<void> {
    try {
        await emailService.correct(message.id, category);
        await refresh();
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not save correction.';
    }
}

async function associate(message: EmailMessage): Promise<void> {
    const applicationId = associationTargets.value[message.id];
    if (!applicationId) {
        error.value = 'Enter an application id first.';
        return;
    }
    try {
        await emailService.associate(message.id, applicationId);
        await refresh();
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not associate message.';
    }
}

async function generateDraft(message: EmailMessage): Promise<void> {
    loading.value = true;
    error.value = '';
    draft.value = null;
    try {
        const response = await emailService.followUp(message.id);
        draft.value = response.data.draft;
        notice.value = 'Draft generated. Review it before sending anything yourself.';
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not generate follow-up draft.';
    } finally {
        loading.value = false;
    }
}

onMounted(refresh);
</script>

<template>
    <div>
        <PageHeading
            title="Employer emails"
            description="Connect Gmail with read-only access, review job-related messages and prepare follow-up drafts. ApplyMate never sends email."
        />

        <p v-if="notice" class="mb-3 text-sm text-emerald-700">{{ notice }}</p>
        <p v-if="error" class="mb-3 text-sm text-rose-700">{{ error }}</p>

        <section class="mb-5 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <h2 class="mb-2 text-sm font-semibold text-slate-800">Gmail connection</h2>
            <p v-if="!status?.configured" class="mb-3 text-sm text-slate-600">
                Gmail OAuth is not configured by the owner. You can review the interface; live connection is unavailable.
            </p>
            <p v-if="status?.connection" class="mb-3 text-sm text-slate-600">
                Status: <strong>{{ status.connection.status }}</strong>
                <span v-if="status.connection.email_address"> — {{ status.connection.email_address }}</span>
                <span v-if="status.connection.last_synced_at"> — last sync {{ status.connection.last_synced_at }}</span>
            </p>
            <div class="flex flex-wrap gap-2">
                <button
                    class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                    :disabled="loading || !status?.configured"
                    @click="connect"
                >
                    Connect Gmail (read-only)
                </button>
                <button
                    v-if="status?.connection?.status === 'connected'"
                    class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                    :disabled="loading"
                    @click="sync(status.connection!)"
                >
                    Synchronize
                </button>
                <button
                    v-if="status?.connection"
                    class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50"
                    :disabled="loading"
                    @click="disconnect(status.connection!)"
                >
                    Disconnect
                </button>
            </div>
            <div class="mt-3 grid gap-2 sm:grid-cols-2">
                <input v-model="callbackCode" class="rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="OAuth code" />
                <input v-model="callbackState" class="rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="OAuth state" />
                <button
                    class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50 sm:col-span-2"
                    :disabled="loading || !callbackCode || !callbackState"
                    @click="completeCallback"
                >
                    Complete authorization
                </button>
            </div>
        </section>

        <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <h2 class="mb-3 text-sm font-semibold text-slate-800">Job-related messages</h2>
            <p v-if="messages.length === 0" class="text-sm text-slate-500">No messages have been synchronized yet.</p>
            <div v-for="message in messages" :key="message.id" class="mb-3 rounded-lg border border-slate-200 p-3">
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <p class="text-sm font-medium text-slate-900">{{ message.subject || '(no subject)' }}</p>
                    <span class="rounded-full bg-blue-50 px-2 py-1 text-xs text-blue-700">
                        {{ message.user_corrected && message.user_category ? message.user_category : message.category }}
                        ({{ Math.round(message.confidence * 100) }}%)
                    </span>
                </div>
                <p class="mt-1 text-xs text-slate-500">{{ message.sender_email || 'unknown sender' }} — {{ message.received_at || 'unknown date' }}</p>
                <p class="mt-2 text-sm text-slate-700">{{ message.snippet }}</p>
                <p v-if="message.explanation" class="mt-1 text-xs text-slate-500">{{ message.explanation }}</p>
                <div class="mt-3 flex flex-wrap gap-2">
                    <select
                        class="rounded-lg border border-slate-300 px-2 py-1 text-xs"
                        :value="message.user_corrected && message.user_category ? message.user_category : message.category"
                        @change="correct(message, ($event.target as HTMLSelectElement).value as EmailCategory)"
                    >
                        <option v-for="category in EMAIL_CATEGORIES" :key="category" :value="category">{{ category }}</option>
                    </select>
                    <input
                        v-model.number="associationTargets[message.id]"
                        class="w-32 rounded-lg border border-slate-300 px-2 py-1 text-xs"
                        type="number"
                        min="1"
                        placeholder="Application ID"
                    />
                    <button class="rounded-lg border border-slate-300 px-3 py-1 text-xs" @click="associate(message)">Associate</button>
                    <button class="rounded-lg bg-slate-900 px-3 py-1 text-xs text-white" @click="generateDraft(message)">Draft follow-up</button>
                </div>
            </div>
        </section>

        <section v-if="draft" class="mt-5 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <h2 class="mb-2 text-sm font-semibold text-slate-800">Follow-up draft (review only)</h2>
            <p class="mb-1 text-sm font-medium text-slate-900">{{ draft.subject }}</p>
            <pre class="whitespace-pre-wrap text-sm text-slate-700">{{ draft.body }}</pre>
            <p v-if="draft.missing_information.length" class="mt-2 text-xs text-amber-700">
                Missing information: {{ draft.missing_information.join(', ') }}
            </p>
            <p class="mt-2 text-xs text-slate-500">ApplyMate does not send email. Review and send it yourself if you choose.</p>
        </section>
    </div>
</template>
