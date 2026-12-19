<script setup lang="ts">
import { onMounted, ref, computed, watch } from 'vue';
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

interface ModelStatus {
    model: string | null;
    availability: string;
    pricing: string;
    pricing_verified: boolean;
    context_length: number | null;
    decision: string;
    blocked_reason: string | null;
    catalog_live_enabled: boolean;
    catalog_stale: boolean;
    last_refresh: string | null;
}

interface SafetyState {
    enforcement_enabled: boolean;
    live_catalog_enabled: boolean;
    allow_paid_models: boolean;
    allow_unknown_pricing: boolean;
}

interface CatalogModel {
    id: string;
    name: string;
    availability: string;
    pricing: string;
    context_length: number | null;
    decision: string;
    blocked_reason: string | null;
    selected: boolean;
}

interface UsageSummary {
    total_requests: number;
    successful: number;
    failed: number;
    today: number;
    this_month: number;
    blocked: number;
    estimated_cost: number | null;
    estimated_cost_known: boolean;
    actual_reported_cost: number | null;
    last_error: string | null;
}

const loading = ref(true);
const saving = ref(false);
const testing = ref(false);
const error = ref('');
const success = ref('');
const testResult = ref<{ ok: boolean; message: string } | null>(null);

const providers = ref<Provider[]>([]);
const activeProvider = ref('openrouter');
const fallbackProvider = ref('ollama');
const activeModel = ref('');
const previousProvider = ref('');
const apiKey = ref('');
const baseUrl = ref('');
const temperature = ref(0.7);
const maxTokens = ref(1024);

const usage = ref<UsageSummary | null>(null);
const modelStatus = ref<ModelStatus | null>(null);
const safety = ref<SafetyState | null>(null);
const catalogModels = ref<CatalogModel[]>([]);
const selectingModelId = ref('');
const modelSearch = ref('');
const catalogError = ref('');
const maskedKey = computed(() => providers.value.find((p) => p.name === activeProvider.value)?.masked_api_key ?? null);
const filteredModels = computed(() => {
    const needle = modelSearch.value.trim().toLowerCase();
    if (!needle) return catalogModels.value.slice(0, 50);
    return catalogModels.value
        .filter((m) => m.id.toLowerCase().includes(needle) || (m.name ?? '').toLowerCase().includes(needle))
        .slice(0, 50);
});

watch(activeProvider, (value) => {
    if (previousProvider.value && value !== previousProvider.value) {
        activeModel.value = '';
    }
    previousProvider.value = value;
});

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const [settingsRes, usageRes, modelsRes] = await Promise.all([
            api.get('/ai/settings'),
            api.get('/ai/usage').catch(() => null),
            api.get('/ai/models').catch(() => null),
        ]);
        const s = settingsRes.data;
        activeProvider.value = s.active_provider;
        fallbackProvider.value = s.fallback_provider ?? '';
        activeModel.value = s.active_model ?? '';
        previousProvider.value = s.active_provider;
        temperature.value = s.temperature;
        maxTokens.value = s.max_tokens;
        providers.value = s.providers ?? [];
        const p = providers.value.find((x) => x.name === activeProvider.value);
        baseUrl.value = p?.base_url ?? '';
        if (usageRes) usage.value = usageRes.data.summary;
        modelStatus.value = s.model_status ?? null;
        safety.value = s.safety ?? null;
        if (modelsRes) {
            catalogModels.value = modelsRes.data.models ?? [];
            catalogError.value = modelsRes.data.live_enabled ? '' : 'Live catalog access is not enabled.';
        }
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        if (status === 403) error.value = 'Admin access required.';
        else error.value = 'Failed to load AI settings.';
    } finally {
        loading.value = false;
    }
}

async function save(successMessage = 'Settings saved.'): Promise<void> {
    saving.value = true;
    error.value = '';
    success.value = '';
    try {
        await api.put('/ai/settings', {
            active_provider: activeProvider.value,
            fallback_provider: fallbackProvider.value,
            active_model: activeModel.value || null,
            api_key: apiKey.value || null,
            base_url: baseUrl.value || null,
            temperature: temperature.value,
            max_tokens: maxTokens.value,
        });
        apiKey.value = '';
        success.value = successMessage;
        await load();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        error.value = resp?.data?.message ?? 'Failed to save settings.';
    } finally {
        saving.value = false;
    }
}

async function selectModel(model: CatalogModel): Promise<void> {
    if (model.selected || selectingModelId.value) return;
    selectingModelId.value = model.id;
    activeModel.value = model.id;
    try {
        await save(`Model selected: ${model.id}`);
    } finally {
        selectingModelId.value = '';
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
                        <label class="block text-sm font-medium text-slate-700">Fallback provider</label>
                        <select v-model="fallbackProvider" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                            <option value="">None</option>
                            <option v-for="p in providers" :key="p.name" :value="p.name">
                                {{ p.display_name }}{{ p.configured ? '' : ' (not configured)' }}
                            </option>
                        </select>
                        <p class="mt-1 text-xs text-slate-400">Used only when the primary provider has an eligible failure.</p>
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
                        @click="save()"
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

            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Model safety</h2>
                <p class="mt-1 text-xs text-slate-500">
                    Pricing and availability come from verified catalog metadata. Frontend status is informational;
                    the backend enforces these checks before every request.
                </p>
                <div v-if="modelStatus" class="mt-4 grid grid-cols-2 gap-4 text-sm sm:grid-cols-4">
                    <div>
                        <p class="text-xs text-slate-500">Availability</p>
                        <p class="font-medium text-slate-900">{{ modelStatus.availability }}</p>
                    </div>
                    <div>
                        <p class="text-xs text-slate-500">Pricing</p>
                        <p class="font-medium" :class="modelStatus.pricing === 'FREE' ? 'text-emerald-600' : 'text-red-600'">
                            {{ modelStatus.pricing }}{{ modelStatus.pricing_verified ? '' : ' (unverified)' }}
                        </p>
                    </div>
                    <div>
                        <p class="text-xs text-slate-500">Context limit</p>
                        <p class="font-medium text-slate-900">{{ modelStatus.context_length ?? 'Unknown' }}</p>
                    </div>
                    <div>
                        <p class="text-xs text-slate-500">Decision</p>
                        <p class="font-medium" :class="modelStatus.decision === 'ALLOWED' ? 'text-emerald-600' : 'text-red-600'">
                            {{ modelStatus.decision }}
                        </p>
                    </div>
                </div>
                <p v-if="modelStatus?.blocked_reason" class="mt-3 text-sm text-red-600" role="alert">
                    Blocked: {{ modelStatus.blocked_reason }}
                </p>
                <p class="mt-3 text-xs text-slate-400">
                    Catalog refresh: {{ modelStatus?.last_refresh ?? 'never' }}
                    <span v-if="modelStatus?.catalog_stale"> · stale metadata</span>
                    <span v-if="safety && !safety.enforcement_enabled"> · backend enforcement pending owner approval</span>
                </p>
            </section>

            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Available models</h2>
                <p v-if="catalogError" class="mt-2 text-sm text-amber-600">{{ catalogError }}</p>
                <input
                    v-model="modelSearch"
                    type="search"
                    placeholder="Search models"
                    class="mt-3 block w-full max-w-sm rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                />
                <div class="mt-3 max-h-72 overflow-y-auto divide-y divide-slate-100">
                    <div
                        v-for="model in filteredModels"
                        :key="model.id"
                        class="flex items-center justify-between gap-3 rounded-md px-2 py-2 transition-colors"
                        :class="model.id === activeModel
                            ? 'bg-emerald-50 shadow-[inset_3px_0_0_0_#059669]'
                            : 'hover:bg-slate-50'"
                    >
                        <div class="min-w-0">
                            <p class="truncate text-sm font-medium text-slate-800">
                                {{ model.id }}
                                <span
                                    v-if="model.selected"
                                    class="ml-2 inline-flex items-center rounded-full bg-emerald-100 px-2 py-0.5 align-middle text-[10px] font-semibold text-emerald-700"
                                >✓ Active</span>
                                <span
                                    v-else-if="model.id === activeModel"
                                    class="ml-2 inline-flex items-center rounded-full bg-amber-100 px-2 py-0.5 align-middle text-[10px] font-semibold text-amber-700"
                                >Selected — saving…</span>
                            </p>
                            <p class="text-xs text-slate-500">
                                {{ model.pricing }} · {{ model.availability }}
                                <span v-if="model.blocked_reason"> · {{ model.blocked_reason }}</span>
                            </p>
                        </div>
                        <button
                            type="button"
                            :disabled="model.decision !== 'ALLOWED' || model.selected || selectingModelId !== ''"
                            class="shrink-0 rounded-lg border px-3 py-1 text-xs font-medium transition disabled:cursor-not-allowed"
                            :class="model.selected
                                ? 'border-emerald-600 bg-emerald-600 text-white disabled:cursor-default disabled:opacity-100'
                                : 'border-slate-300 text-slate-700 hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 active:scale-95 disabled:opacity-40'"
                            @click="selectModel(model)"
                        >
                            <span
                                v-if="selectingModelId === model.id"
                                class="mr-1 inline-block h-3 w-3 animate-spin rounded-full border-2 border-current border-t-transparent align-[-2px]"
                                aria-hidden="true"
                            ></span>
                            {{ selectingModelId === model.id ? 'Selecting…' : model.selected ? '✓ Selected' : 'Select' }}
                        </button>
                    </div>
                    <p v-if="filteredModels.length === 0" class="py-4 text-center text-sm text-slate-400">No models available.</p>
                </div>
            </section>

            <section v-if="usage" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Usage summary</h2>
                <div class="mt-3 grid grid-cols-3 gap-4 text-center sm:grid-cols-6">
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
                    <div>
                        <p class="text-2xl font-semibold text-slate-900">{{ usage.today }}</p>
                        <p class="text-xs text-slate-500">Today</p>
                    </div>
                    <div>
                        <p class="text-2xl font-semibold text-slate-900">{{ usage.this_month }}</p>
                        <p class="text-xs text-slate-500">This month</p>
                    </div>
                    <div>
                        <p class="text-2xl font-semibold text-amber-600">{{ usage.blocked }}</p>
                        <p class="text-xs text-slate-500">Blocked</p>
                    </div>
                </div>
                <p class="mt-4 text-xs text-slate-500">
                    Estimated cost:
                    <span v-if="!usage.estimated_cost_known || usage.estimated_cost === null">Unknown (no estimate recorded)</span>
                    <span v-else>{{ usage.estimated_cost }}</span>
                    · Actual reported cost:
                    <span v-if="usage.actual_reported_cost === null">Unknown (schema approval pending)</span>
                    <span v-else>{{ usage.actual_reported_cost }}</span>
                </p>
                <p v-if="usage.last_error" class="mt-2 text-xs text-red-600">Last error: {{ usage.last_error }}</p>
            </section>
        </template>
    </div>
</template>
