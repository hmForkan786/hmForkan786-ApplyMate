<?php

namespace App\Services;

use Illuminate\Support\Facades\Http;

/**
 * Fetch a source page through the local Playwright worker.
 *
 * Needed for JavaScript-rendered listings where the raw HTML is an empty
 * shell. The worker re-applies its own SSRF guard to the navigation and every
 * subresource, is read-only (no forms, no submissions) and returns bounded
 * HTML. Laravel still validates the URL before asking the worker to open it.
 * Fail-closed: unconfigured worker or unsafe URL means no fetch.
 */
class SourceBrowserFetchService
{
    private const MAX_HTML_BYTES = 2097152;

    public function __construct(private SourceValidationService $validation) {}

    public function configured(): bool
    {
        return $this->endpoint() !== null && (string) config('services.browser_worker.token', '') !== '';
    }

    /** @return array{ok: bool, html?: string, reason?: string} */
    public function fetch(string $url): array
    {
        if (! $this->configured()) {
            return ['ok' => false, 'reason' => 'browser_worker_unconfigured'];
        }

        $checked = $this->validation->checkUrl($url);
        if (! $checked['ok']) {
            return ['ok' => false, 'reason' => (string) ($checked['reason'] ?? 'unsafe_url')];
        }

        try {
            $response = Http::timeout((int) config('services.browser_worker.timeout', 90))
                ->connectTimeout(5)
                ->withHeaders(['X-Worker-Token' => (string) config('services.browser_worker.token', '')])
                ->post($this->endpoint() . '/render', [
                    'url' => $url,
                    'max_bytes' => self::MAX_HTML_BYTES,
                ]);
        } catch (\Throwable) {
            return ['ok' => false, 'reason' => 'browser_worker_unreachable'];
        }

        if (! $response->successful()) {
            return ['ok' => false, 'reason' => 'browser_worker_http_' . $response->status()];
        }

        $data = $response->json();
        if (! is_array($data) || ($data['ok'] ?? false) !== true || ! is_string($data['html'] ?? null)) {
            return ['ok' => false, 'reason' => (string) ($data['reason'] ?? 'browser_worker_invalid_response')];
        }

        $html = (string) $data['html'];
        if (strlen($html) > self::MAX_HTML_BYTES) {
            return ['ok' => false, 'reason' => 'browser_body_too_large'];
        }

        return ['ok' => true, 'html' => $html];
    }

    private function endpoint(): ?string
    {
        $url = rtrim((string) config('services.browser_worker.url', ''), '/');
        if ($url === '') {
            return null;
        }
        $parts = parse_url($url);
        if (! is_array($parts) || empty($parts['host'])) {
            return null;
        }
        $scheme = strtolower((string) ($parts['scheme'] ?? ''));
        $host = strtolower((string) $parts['host']);
        if ($scheme === 'https') {
            return $url;
        }
        if ($scheme === 'http' && in_array($host, ['localhost', '127.0.0.1', '::1'], true)) {
            return $url;
        }

        return null;
    }
}
