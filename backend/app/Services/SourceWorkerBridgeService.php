<?php

namespace App\Services;

use Illuminate\Support\Facades\Http;

/**
 * HMAC-signed JSON bridge from Laravel to the local Python worker.
 *
 * The worker performs deterministic extraction only. Laravel is responsible
 * for SSRF-safe fetching, DNS pinning and URL canonicalization before any
 * payload is sent. No browser actions, form submissions or generated code are
 * involved. Fail-closed when either the URL or secret is not configured.
 */
class SourceWorkerBridgeService
{
    private const MAX_ITEMS = 10;
    private const NONCE_BYTES = 16;

    public function __construct(private SourceValidationService $validation) {}

    public function configured(): bool
    {
        return $this->endpoint() !== null && (string) config('services.source_worker.secret', '') !== '';
    }

    /** @return array<string, mixed> */
    public function submit(string $html, array $selectors, string $baseUrl): array
    {
        if (! $this->configured()) {
            return $this->fail('bridge_unconfigured', 'Source worker bridge is not configured.');
        }
        if (mb_strlen($html) > 2097152) {
            return $this->fail('payload_too_large', 'Extraction payload exceeds 2 MB.');
        }
        $checked = $this->validation->checkUrl($baseUrl);
        if (! $checked['ok']) {
            return $this->fail('unsafe_base_url', 'Base URL failed safety validation.');
        }

        $body = json_encode(
            ['html' => $html, 'selectors' => $selectors, 'base_url' => $baseUrl],
            JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR,
        );
        $timestamp = (string) time();
        $nonce = bin2hex(random_bytes(self::NONCE_BYTES));
        $secret = (string) config('services.source_worker.secret');
        $signature = hash_hmac('sha256', $timestamp . "\n" . $nonce . "\n" . $body, $secret);

        try {
            $response = Http::timeout((int) config('services.source_worker.timeout', 15))
                ->connectTimeout(5)
                ->withHeaders([
                    'X-ApplyMate-Timestamp' => $timestamp,
                    'X-ApplyMate-Nonce' => $nonce,
                    'X-ApplyMate-Signature' => $signature,
                    'Content-Type' => 'application/json',
                ])
                ->withBody($body)
                ->post($this->endpoint() . '/source-extract');
        } catch (\Throwable) {
            return $this->fail('bridge_unreachable', 'Source worker could not be reached.');
        }
        if (! $response->successful()) {
            return $this->fail('bridge_http_error', 'Source worker rejected the request.', [
                'status' => $response->status(),
            ]);
        }
        $data = $response->json();
        if (! is_array($data) || ($data['ok'] ?? false) !== true || ! is_array($data['items'] ?? null)) {
            return $this->fail('bridge_invalid_response', 'Source worker returned an invalid response.');
        }
        $items = [];
        foreach (array_slice($data['items'], 0, self::MAX_ITEMS) as $item) {
            if (! is_array($item)) {
                continue;
            }
            $items[] = array_intersect_key($item, array_flip([
                'title', 'company_name', 'location', 'description', 'employment_type', 'salary', 'source_url',
            ]));
        }

        return ['ok' => true, 'count' => count($items), 'items' => $items];
    }

    private function endpoint(): ?string
    {
        $url = rtrim((string) config('services.source_worker.url', ''), '/');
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
        if ($scheme === 'http' && ($host === 'localhost' || $host === '127.0.0.1' || $host === '::1')) {
            return $url;
        }

        return null;
    }

    /** @return array<string, mixed> */
    private function fail(string $reason, string $message, array $extra = []): array
    {
        return array_merge(['ok' => false, 'reason' => $reason, 'message' => $message], $extra);
    }
}
