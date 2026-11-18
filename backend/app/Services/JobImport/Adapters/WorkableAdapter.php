<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/**
 * Workable public careers widget adapter.
 *
 * Uses Workable's publicly accessible, credential-free widget endpoint:
 *   https://apply.workable.com/api/v1/widget/accounts/{subdomain}?details=true
 * This is the same public data source used for Workable-hosted career pages
 * and embeddable widgets (no employer API credentials required). Only the
 * public account subdomain is configurable; the API host is fixed (SSRF-safe).
 */
class WorkableAdapter implements JobSourceAdapter
{
    private const TIMEOUT_SECONDS = 15;

    public function supports(string $type): bool
    {
        return $type === 'workable';
    }

    /**
     * @return list<array<string,mixed>>
     */
    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $subdomain = $config['subdomain'] ?? null;

        if (! is_string($subdomain) || preg_match('/^[A-Za-z0-9._-]{1,200}$/', $subdomain) !== 1) {
            throw new \RuntimeException('Missing or invalid Workable subdomain.');
        }

        $url = 'https://apply.workable.com/api/v1/widget/accounts/' . $subdomain . '?details=true';

        $response = Http::timeout(self::TIMEOUT_SECONDS)
            ->retry(3, 500, fn (\Throwable $exception): bool => $exception instanceof ConnectionException, false)
            ->get($url);

        if ($response->status() === 429) {
            throw new \RuntimeException('Workable rate limit exceeded (429).');
        }
        if (! $response->successful()) {
            throw new \RuntimeException('Workable request failed with status ' . $response->status() . '.');
        }

        $data = $response->json();

        if (! is_array($data) || ! isset($data['jobs']) || ! is_array($data['jobs'])) {
            throw new \RuntimeException('Malformed Workable response.');
        }

        $items = [];

        foreach ($data['jobs'] as $item) {
            if (is_array($item)) {
                $items[] = $this->normalizeItem($item, $source);
            }
        }

        return $items;
    }

    /**
     * Map a single Workable widget job to the import pipeline's normalized
     * shape. Only fields explicitly present in the response are populated.
     *
     * @return array<string,mixed>
     */
    private function normalizeItem(array $item, JobSource $source): array
    {
        $location = $item['location'] ?? null;
        $locationString = null;
        $country = null;

        if (is_array($location)) {
            $parts = array_values(array_filter(array_map(
                fn ($part) => is_scalar($part) ? trim((string) $part) : '',
                [$location['city'] ?? null, $location['region'] ?? null, $location['country'] ?? null],
            ), fn ($part) => $part !== ''));
            $locationString = $parts ? implode(', ', $parts) : null;
            $country = is_scalar($location['country'] ?? null) ? trim((string) $location['country']) ?: null : null;
        } elseif (is_scalar($location)) {
            $locationString = trim((string) $location) ?: null;
        }

        $description = '';
        if (is_string($item['description'] ?? null) && trim($item['description']) !== '') {
            $description = $this->htmlToText($item['description']);
        }

        // telecommuting is an explicit boolean flag when present.
        $remoteType = null;
        if (($item['telecommuting'] ?? null) === true || (($location['telecommuting'] ?? null) === true)) {
            $remoteType = 'remote';
        }

        return [
            'job_source_id' => $source->id,
            'title' => isset($item['title']) ? trim((string) $item['title']) : null,
            'description' => $description,
            'source_url' => $item['url'] ?? ($item['shortlink'] ?? ($item['application_url'] ?? null)),
            'external_id' => isset($item['shortcode']) ? (string) $item['shortcode'] : (isset($item['code']) ? (string) $item['code'] : null),
            'location' => $locationString,
            'country' => $country,
            'employment_type' => is_scalar($item['employment_type'] ?? null) ? trim((string) $item['employment_type']) : null,
            'remote_type' => $remoteType,
            'posted_at' => $item['published_on'] ?? ($item['created_at'] ?? null),
        ];
    }

    private function htmlToText(string $html): string
    {
        $text = html_entity_decode(strip_tags($html), ENT_QUOTES | ENT_HTML5, 'UTF-8');

        return trim(preg_replace('/\s+/', ' ', $text) ?? '');
    }
}
