/**
 * Central client logger.
 *
 * Two sinks: the browser console and (inside the Tauri shell) the
 * persistent, size-capped client log written by the `log_client_event`
 * command. This module must never throw and must never import the API
 * client (api.ts imports this logger), so persistence goes through
 * `window.__TAURI_INTERNALS__` directly and failures are swallowed.
 *
 * Secrets are redacted before anything leaves this module: object keys
 * matching token/password/secret/authorization/cookie-style names are
 * replaced, and free-text is scrubbed for bearer tokens and
 * `key=value` credential patterns. The Rust command additionally caps
 * lengths and strips control characters.
 */

export type LogLevel = 'debug' | 'info' | 'warn' | 'error';

type Meta = Record<string, unknown>;

const SECRET_KEY = /(password|passwd|pwd|token|secret|authorization|cookie|xsrf|api[-_]?key|credential)/i;
const MAX_TEXT_CHARS = 2_000;
const MAX_DEPTH = 4;

export function sanitizeText(text: string): string {
    return text
        .replace(/(bearer\s+)\S+/gi, '$1[redacted]')
        .replace(/((?:password|passwd|pwd|token|secret|api[-_]?key)\s*[:=]\s*)\S+/gi, '$1[redacted]')
        .slice(0, MAX_TEXT_CHARS);
}

export function sanitizeValue(value: unknown, depth = 0): unknown {
    if (value === null || value === undefined) {
        return value;
    }
    if (typeof value === 'string') {
        return sanitizeText(value);
    }
    if (typeof value === 'number' || typeof value === 'boolean') {
        return value;
    }
    if (value instanceof Error) {
        return { name: value.name, message: sanitizeText(value.message) };
    }
    if (depth > MAX_DEPTH) {
        return '[truncated]';
    }
    if (Array.isArray(value)) {
        return value.slice(0, 20).map((entry) => sanitizeValue(entry, depth + 1));
    }
    if (typeof value === 'object') {
        const out: Record<string, unknown> = {};
        for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
            out[key] = SECRET_KEY.test(key) ? '[redacted]' : sanitizeValue(entry, depth + 1);
        }
        return out;
    }
    return sanitizeText(String(value));
}

function persist(level: LogLevel, message: string, meta: Meta | undefined): void {
    try {
        const internals = (window as unknown as {
            __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
        }).__TAURI_INTERNALS__;
        if (!internals) {
            return;
        }
        void internals
            .invoke('log_client_event', { level, message, meta: meta ?? null })
            .catch(() => undefined);
    } catch {
        // Logging must never break the caller.
    }
}

function write(level: LogLevel, message: string, meta?: Meta): void {
    try {
        const safeMessage = sanitizeText(message);
        const safeMeta = meta ? (sanitizeValue(meta) as Meta) : undefined;
        const prefix = `[applymate:${level}]`;
        if (level === 'error') {
            console.error(prefix, safeMessage, safeMeta ?? '');
        } else if (level === 'warn') {
            console.warn(prefix, safeMessage, safeMeta ?? '');
        } else if (level === 'debug') {
            console.debug(prefix, safeMessage, safeMeta ?? '');
        } else {
            console.log(prefix, safeMessage, safeMeta ?? '');
        }
        persist(level, safeMessage, safeMeta);
    } catch {
        // Logging must never break the caller.
    }
}

export const logger = {
    debug: (message: string, meta?: Meta) => write('debug', message, meta),
    info: (message: string, meta?: Meta) => write('info', message, meta),
    warn: (message: string, meta?: Meta) => write('warn', message, meta),
    error: (message: string, meta?: Meta) => write('error', message, meta),
};
