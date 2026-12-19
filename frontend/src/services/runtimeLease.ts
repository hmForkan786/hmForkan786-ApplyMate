import api from './api';

/**
 * Browser Dashboard session lease producer (D-07).
 *
 * The backend lease is an opaque, per-tab identifier. No Sanctum session id,
 * control credential or lease secret is stored in browser code or logged.
 * Registration/heartbeat failures mark the lease Unknown through the
 * authenticated backend endpoint so Stop fails closed instead of treating a
 * failed client as zero activity.
 */

const LEASE_KEY = 'applymate.runtime.lease.client_id';
const HEARTBEAT_MS = 20_000;

let clientId: string | null = null;
let timer: ReturnType<typeof setInterval> | null = null;
let started = false;
let leaseGeneration = 0;

function opaqueId(): string {
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

function currentId(): string {
    if (clientId) return clientId;
    let stored = sessionStorage.getItem(LEASE_KEY);
    if (!stored || !/^[a-f0-9]{32}$/.test(stored)) {
        stored = opaqueId();
        sessionStorage.setItem(LEASE_KEY, stored);
    }
    clientId = stored;
    return stored;
}

async function markUnknown(): Promise<void> {
    try {
        await api.post('/runtime/session/unknown', { client_id: currentId() });
    } catch {
        // Best effort only. The backend lease TTL also fails closed.
    }
}

async function registerWithRetry(generation: number): Promise<void> {
    const id = currentId();
    for (let attempt = 0; attempt < 3; attempt++) {
        if (!started || generation !== leaseGeneration) return;
        try {
            const { data } = await api.post<{ expires_at: number | null }>('/runtime/session/register', {
                client_id: id,
                kind: 'dashboard',
            });
            if (data?.expires_at) return;
            // An unknown/expired registration response means the client must
            // register again rather than continuing with a dead lease.
            break;
        } catch {
            await new Promise((resolve) => setTimeout(resolve, 250 * (attempt + 1)));
        }
    }
    if (started && generation === leaseGeneration) {
        await markUnknown();
    }
}

async function heartbeat(generation: number): Promise<void> {
    if (!started || generation !== leaseGeneration) return;
    const id = currentId();
    try {
        const { data } = await api.post<{ expires_at: number | null }>('/runtime/session/heartbeat', {
            client_id: id,
        });
        if (!data?.expires_at && started && generation === leaseGeneration) {
            await registerWithRetry(generation);
        }
    } catch {
        if (started && generation === leaseGeneration) {
            await markUnknown();
        }
    }
}

/** Registers this tab and starts periodic authenticated heartbeats. */
export async function startDashboardLease(): Promise<void> {
    if (started) return;
    started = true;
    const generation = ++leaseGeneration;
    void registerWithRetry(generation);
    timer = setInterval(() => void heartbeat(generation), HEARTBEAT_MS);
    window.addEventListener('pagehide', () => void releaseDashboardLease());
}

/** Releases the lease on explicit logout/application shutdown where possible. */
export async function releaseDashboardLease(): Promise<void> {
    const generation = leaseGeneration;
    leaseGeneration++;
    started = false;
    if (timer !== null) {
        clearInterval(timer);
        timer = null;
    }
    try {
        await api.post('/runtime/session/release', { client_id: currentId() });
    } catch {
        if (generation === leaseGeneration - 1) {
            await markUnknown();
        }
    }
}

export function isLeaseActive(): boolean {
    return started;
}
