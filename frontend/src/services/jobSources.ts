import api from './api';

export interface Source {
    id: number;
    name: string;
    canonical_url: string | null;
    base_url: string | null;
    source_category: string | null;
    country_or_region: string | null;
    job_categories: string[] | null;
    job_types: string[] | null;
    work_mode_coverage: string[] | null;
    description: string | null;
    discovery_method: string | null;
    verification_status: string;
    integration_method: string;
    lifecycle_status: string;
    last_successful_sync_at: string | null;
    last_attempted_sync_at: string | null;
    next_scheduled_sync_at: string | null;
    discovered_jobs_count: number;
    active_jobs_count: number;
    health_status: string;
    health_score: number;
    user_notes: string | null;
    priority: number;
    created_at?: string;
}

export interface SyncRun {
    id: number;
    job_source_id: number;
    status: string;
    items_fetched: number;
    items_created: number;
    items_deduped: number;
    duration_ms: number;
    error_summary: string | null;
    created_at: string;
}

export interface HealthCheck {
    id: number;
    http_status: number | null;
    final_url: string | null;
    latency_ms: number;
    sample_count: number;
    normalization_ok: boolean;
    duplicate_count: number;
    error: string | null;
    created_at: string;
}

export interface DiscoveryResult {
    id: number;
    website_name: string;
    url: string;
    description: string | null;
    source_category: string | null;
    country_region: string | null;
    search_query: string;
    discovered_at: string;
    evidence_urls: string[];
    verification_status: string;
    confidence_score: number;
    confidence_basis: string | null;
    decision: string;
}

export interface PreviewEntry {
    row: number;
    raw: Record<string, string>;
    normalized: Record<string, string | number>;
    reason?: string;
    first_row?: number;
}

export interface ImportPreview {
    ok: boolean;
    reason?: string;
    headers?: Record<string, string>;
    valid: PreviewEntry[];
    duplicates: PreviewEntry[];
    invalid: PreviewEntry[];
    counts: { valid: number; duplicates: number; invalid: number };
}

export interface TestResult {
    ok: boolean;
    reason?: string;
    message?: string;
    http_status?: number;
    final_url?: string;
    latency_ms?: number;
    integration_method?: string;
    sample_count?: number;
    normalization_ok?: boolean;
    duplicate_count?: number;
    health_check_id?: number;
}

export interface AdapterVersion {
    id: number;
    version: number;
    spec: Record<string, unknown>;
    approved: boolean;
    enabled: boolean;
    fixture_result: Record<string, unknown> | null;
    created_at: string;
}

export interface SourceDiagnosis {
    source_id: number;
    url: string;
    classification: 'ok' | 'blocked' | 'js_only' | 'no_listing' | 'unreachable';
    detail: string;
    suggested_method: string | null;
    suggested_rss_url: string | null;
    signals: {
        title?: string;
        anchors?: number;
        job_links?: number;
        scripts?: number;
        json_ld?: boolean;
        rss_feeds?: string[];
        robots_disallowed?: boolean;
        reason?: string;
    };
}

const BASE = '/job-source-library';
export const MAX_IMPORT_BYTES = 10 * 1024 * 1024;

function filenameFromDisposition(value: unknown, fallback: string): string {
    if (typeof value !== 'string') return fallback;
    const star = /filename\*\s*=\s*(?:UTF-8'')?([^;]+)/i.exec(value);
    const plain = /filename="?([^";]+)"?/i.exec(value);
    let name = (star?.[1] ?? plain?.[1] ?? '').trim();
    if (!name) return fallback;
    try {
        name = decodeURIComponent(name);
    } catch {
        // Keep the raw header value when it is not URL-encoded.
    }
    if (/[\\/]/.test(name) || name.includes('..')) return fallback;
    return name;
}

function saveBlob(blob: Blob, filename: string): void {
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = filename;
    anchor.rel = 'noopener';
    anchor.style.display = 'none';
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1500);
}

/**
 * Error bodies for blob downloads arrive as Blob instances. Convert them back
 * to the JSON/text shape `errorText` understands before rethrowing.
 */
async function normalizeBlobError(err: unknown): Promise<unknown> {
    const response = (err as { response?: { data?: unknown } } | null)?.response;
    if (response && typeof Blob !== 'undefined' && response.data instanceof Blob) {
        try {
            const text = await response.data.text();
            try {
                response.data = JSON.parse(text);
            } catch {
                response.data = { message: text.trim() };
            }
        } catch {
            // Keep the original error when the body cannot be read.
        }
    }
    return err;
}

export async function dashboard(): Promise<Record<string, unknown>> {
    const { data } = await api.get(`${BASE}/dashboard`);
    return data;
}

/**
 * Accept both shapes the API returns: a plain array, or a Laravel paginator
 * wrapped as { data: { data: [...], prev_page_url: null, ... } }. Iterating the
 * paginator object directly made v-for read `.id` on null page links.
 */
function listPayload<T>(payload: unknown): T[] {
    if (Array.isArray(payload)) return payload as T[];
    const nested = (payload as { data?: unknown } | null)?.data;
    return Array.isArray(nested) ? (nested as T[]) : [];
}

export async function listSources(params: { status?: string; search?: string } = {}): Promise<Source[]> {
    const { data } = await api.get(`${BASE}/`, { params });
    return listPayload<Source>(data.data);
}

export async function getSource(id: number): Promise<Source> {
    const { data } = await api.get(`${BASE}/${id}`);
    return data.data;
}

export async function createSource(payload: Record<string, string>): Promise<Source> {
    const { data } = await api.post(`${BASE}/`, payload);
    return data.data;
}

export async function diagnoseSource(id: number): Promise<SourceDiagnosis> {
    const { data } = await api.post(`${BASE}/${id}/diagnose`);
    return data;
}

export async function updateSource(id: number, payload: Record<string, unknown>): Promise<Source> {
    const { data } = await api.put(`${BASE}/${id}`, payload);
    return data.data;
}

export async function deleteSource(id: number): Promise<void> {
    await api.delete(`${BASE}/${id}`);
}

export async function previewImport(file: File, sheet?: string): Promise<ImportPreview> {
    const form = new FormData();
    form.append('file', file);
    if (sheet) form.append('sheet', sheet);
    const { data } = await api.post(`${BASE}/import/preview`, form, {
        // The shared client defaults to application/json. Declare multipart
        // per request so Axios keeps the FormData; the browser adapter then
        // drops this header and lets the browser add the real boundary.
        headers: { 'Content-Type': 'multipart/form-data' },
        timeout: 120_000,
    });
    return data;
}

export async function confirmImport(rows: PreviewEntry[]): Promise<{ created: number; import_id: number }> {
    const { data } = await api.post(`${BASE}/import/confirm`, { rows, confirm: 'IMPORT' });
    return data;
}

export async function discover(query: string): Promise<{
    ok: boolean;
    provider: Record<string, unknown>;
    count: number;
    results: DiscoveryResult[];
}> {
    const { data } = await api.post(`${BASE}/discover`, { query });
    return data;
}

export async function decideDiscovery(id: number, decision: string): Promise<void> {
    await api.post(`${BASE}/discoveries/${id}/decision`, { decision });
}

export async function validateWebsite(url: string): Promise<Record<string, unknown>> {
    const { data } = await api.post(`${BASE}/validate`, { url });
    return data;
}

export async function testConnection(id: number, payload: Record<string, unknown>): Promise<TestResult> {
    const { data } = await api.post(`${BASE}/${id}/test`, payload);
    return data;
}

export async function saveIntegration(id: number, payload: Record<string, unknown>): Promise<void> {
    await api.post(`${BASE}/${id}/integrate`, payload);
}

export async function connectSource(id: number, evidence: Record<string, boolean>): Promise<void> {
    await api.post(`${BASE}/${id}/connect`, { evidence, confirm: 'CONNECT' });
}

export async function syncSource(id: number): Promise<Record<string, unknown>> {
    const { data } = await api.post(`${BASE}/${id}/sync`);
    return data;
}

export async function scheduleSource(id: number, interval: string): Promise<void> {
    await api.post(`${BASE}/${id}/schedule`, { interval });
}

export async function sourceSyncRuns(id: number): Promise<SyncRun[]> {
    const { data } = await api.get(`${BASE}/${id}/sync-runs`);
    return listPayload<SyncRun>(data.data);
}

export async function sourceHealthChecks(id: number): Promise<HealthCheck[]> {
    const { data } = await api.get(`${BASE}/${id}/health`);
    return listPayload<HealthCheck>(data.data);
}

export async function analyzeStructure(id: number, payload: Record<string, unknown>): Promise<Record<string, unknown>> {
    const { data } = await api.post(`${BASE}/${id}/analyze`, payload);
    return data;
}

export async function sourceAdapters(id: number): Promise<AdapterVersion[]> {
    const { data } = await api.get(`${BASE}/${id}/adapters`);
    return listPayload<AdapterVersion>(data.data);
}

export async function approveAdapter(id: number, fixtureHtml: string): Promise<void> {
    await api.post(`${BASE}/adapters/${id}/approve`, { fixture_html: fixtureHtml, confirm: 'APPROVE_ADAPTER' });
}

export async function toggleAdapter(id: number, enabled: boolean): Promise<void> {
    await api.post(`${BASE}/adapters/${id}/toggle`, { enabled });
}

export async function downloadTemplate(format: 'csv' | 'xlsx'): Promise<string> {
    try {
        const response = await api.get(`${BASE}/template/${format}`, {
            responseType: 'blob',
            timeout: 60_000,
        });
        const fallback = `applymate-sources-template.${format}`;
        const filename = filenameFromDisposition(response.headers?.['content-disposition'], fallback);
        saveBlob(response.data as Blob, filename);
        return filename;
    } catch (err) {
        throw await normalizeBlobError(err);
    }
}

export async function downloadReport(preview: ImportPreview, format: 'csv' | 'xlsx'): Promise<string> {
    try {
        const response = await api.post(`${BASE}/import/report`, { preview, format }, {
            responseType: 'blob',
            timeout: 60_000,
        });
        const fallback = `applymate-source-import-report.${format}`;
        const filename = filenameFromDisposition(response.headers?.['content-disposition'], fallback);
        saveBlob(response.data as Blob, filename);
        return filename;
    } catch (err) {
        throw await normalizeBlobError(err);
    }
}

export function errorText(err: unknown): string {
    const error = err as {
        message?: string;
        code?: string;
        response?: { status?: number; data?: unknown };
    };
    const response = error?.response;
    if (!response) {
        if (error?.code === 'ECONNABORTED') return 'The request timed out. Please try again.';
        if (typeof error?.message === 'string' && error.message) {
            return `Could not complete the request: ${error.message}`;
        }
        return 'Request failed. Please check that ApplyMate is running and try again.';
    }
    const status = response.status ?? 0;
    let data = response.data;
    if (typeof data === 'string') {
        const trimmed = data.trim();
        const jsonStart = trimmed.lastIndexOf('{"');
        try {
            data = JSON.parse(jsonStart >= 0 ? trimmed.slice(jsonStart) : trimmed);
        } catch {
            data = null;
        }
    }
    const payload = (data && typeof data === 'object' ? data : {}) as {
        message?: string;
        errors?: Record<string, string[]>;
    };
    if (payload.errors) {
        const messages = Object.values(payload.errors).flat().filter(Boolean);
        if (messages.length) return messages.join(' ');
    }
    if (typeof payload.message === 'string' && payload.message.trim()) {
        return payload.message.trim();
    }
    if (status === 413) return 'The file exceeds the server upload limit (maximum 10 MB).';
    if (status === 401 || status === 419) return 'Your session expired. Please sign in again and retry.';
    if (status === 429) return 'Too many requests. Please wait a moment and try again.';
    return `Request failed (HTTP ${status || 'network error'}). Please try again.`;
}
