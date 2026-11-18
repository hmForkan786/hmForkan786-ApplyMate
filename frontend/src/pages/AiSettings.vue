<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';

interface Provider {
    name: string;
    display_name: string;
    requires_api_key: boolean;
    configured: boolean;
    masked_api_key: string | null;
    base_url: string | null;
    is_active: boolean;
}

const loading = ref(true);
const saving = ref(false);
const testing = ref(false);
const error = ref('');
const success = ref('');
const testResult = ref<{ ok: boolean; message: string } | null>(null);

const providers = ref<Provider[]>([]);
const activeProvider = ref('mock');
const activeModel = ref('');
const apiKey = ref('');
const baseUrl = ref('');
const temperature = ref(0.7);
const maxTokens = ref(1024);

const usage = ref<{ total_requests: number; successful: number; failed: number } | null>(null);
const maskedKey = computed(() => providers.value.find((p) => p.name === activeProvider.value)?.masked_api_key ?? null);

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const [settingsRes, usageRes] = await Promise.all([
            api.get('/ai/settings'),
            api.get('/ai/usage').catch(() => null),
        ]);
        const s = settingsRes.data;
        activeProvider.value = s.active_provider;
        activeModel.value = s.active_model ?? '';
        temperature.value = s.temperature;
        maxTokens.value = s.max_tokens;
        providers.value = s.providers ?? [];
        const p = providers.value.find((x) => x.name === activeProvider.value);
        baseUrl.value = p?.base_url ?? '';
        if (usageRes) usage.value = usageRes.data.summary;
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        if (status === 403) error.value = 'Admin access required.';
        else error.value = 'Failed to load AI settings.';
    } finally {
        loading.value = false;
    }
}

async function save(): Promise<void> {
    saving.value = true;
    error.value = '';
    success.value = '';
    try {
        await api.put('/ai/settings', {
            active_provider: activeProvider.value,
            active_model: activeModel.value || null,
            api_key: apiKey.value || null,
            base_url: baseUrl.value || null,
            temperature: temperature.value,
            max_tokens: maxTokens.value,
        });
        apiKey.value = '';
        success.value = 'Settings saved.';
        await load();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        error.value = resp?.data?.message ?? 'Failed to save settings.';
    } finally {
        saving.value = false;
    }
}

async function testConnection(): Promise<void> {
    testing.value = true;
    testResult.value = null;
    try {
        const res = await api.post('/ai/test', { provider: activeProvider.value });
        testResult.value = res.data;
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        testResult.value = { ok: false, message: resp?.data?.message ?? 'Connection test failed.' };
    } finally {
        testing.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="AI Settings"
            description="Configure the AI provider used by ApplyMate. Admin only."
        />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>
        <p v-if="success" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">
            {{ success }}
        </p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading…</p>
        </div>

        <template v-else>
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Provider</h2>
                <div class="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Active provider</label>
                        <select v-model="activeProvider" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                            <option v-for="p in providers" :key="p.name" :value="p.name">
                                {{ p.display_name }}{{ p.configured ? '' : ' (not configured)' }}
                            </option>
                        </select>
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Model</label>
                        <input v-model="activeModel" type="text" placeholder="e.g. gpt-4o-mini" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">API key</label>
                        <input v-model="apiKey" type="password" placeholder="Leave blank to keep existing" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <p v-if="maskedKey" class="mt-1 text-xs text-slate-400">Current: {{ maskedKey }}</p>
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Base URL (optional)</label>
                        <input v-model="baseUrl" type="url" placeholder="https://..." class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Temperature</label>
                        <input v-model.number="temperature" type="number" step="0.1" min="0" max="2" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Max tokens</label>
                        <input v-model.number="maxTokens" type="number" min="1" max="8192" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                </div>

                <div class="mt-4 flex flex-wrap items-center gap-3">
                    <button
                        type="button"
                        :disabled="saving"
                        class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-60"
                        @click="save"
                    >
                        {{ saving ? 'Saving…' : 'Save settings' }}
                    </button>
                    <button
                        type="button"
                        :disabled="testing"
                        class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 transition-colors hover:bg-slate-50 disabled:opacity-60"
                        @click="testConnection"
                    >
                        {{ testing ? 'Testing…' : 'Test connection' }}
                    </button>
                    <span
                        v-if="testResult"
                        class="text-sm"
                        :class="testResult.ok ? 'text-emerald-600' : 'text-red-600'"
                    >
                        {{ testResult.ok ? '✓' : '✗' }} {{ testResult.message }}
                    </span>
                </div>
            </section>

            <section v-if="usage" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Usage summary</h2>
                <div class="mt-3 grid grid-cols-3 gap-4 text-center">
                    <div>
                        <p class="text-2xl font-semibold text-slate-900">{{ usage.total_requests }}</p>
                        <p class="text-xs text-slate-500">Total requests</p>
                    </div>
                    <div>
                        <p class="text-2xl font-semibold text-emerald-600">{{ usage.successful }}</p>
                        <p class="text-xs text-slate-500">Successful</p>
                    </div>
                    <div>
                        <p class="text-2xl font-semibold text-red-600">{{ usage.failed }}</p>
                        <p class="text-xs text-slate-500">Failed</p>
                    </div>
                </div>
            </section>
        </template>
    </div>
</template>
