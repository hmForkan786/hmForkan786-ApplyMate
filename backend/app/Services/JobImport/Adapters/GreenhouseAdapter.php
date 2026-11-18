<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/**
 * Official Greenhouse public Job Board adapter.
 *
 * Reads one employer's published job board from the credential-free public
 * API endpoint. Only the board token is configurable; the API host is fixed
 * so requests cannot be redirected to internal addresses.
 */
class GreenhouseAdapter implements JobSourceAdapter
{
    private const PER_PAGE = 100;

    private const MAX_PAGES = 50;

    private const TIMEOUT_SECONDS = 15;

    public function supports(string $type): bool
    {
        return $type === 'greenhouse';
    }

    /**
     * @return list<array<string,mixed>>
     */
    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $token = $config['board_token'] ?? null;

        if (! is_string($token) || preg_match('/^[A-Za-z0-9._-]{1,200}$/', $token) !== 1) {
            throw new \RuntimeException('Missing or invalid Greenhouse board token.');
        }

        $baseUrl = 'https://boards-api.greenhouse.io/v1/boards/' . $token . '/jobs';
        $items = $this->fetchAllPages($baseUrl);

        return array_map(
            fn (array $item): array => $this->normalizeItem($item, $source),
            $items,
        );
    }

    /**
     * Fetch all job pages, stopping on a short page, a reached total, or a page
     * that adds no new identifiers (some deployments ignore the page cursor).
     *
     * @return list<array<string,mixed>>
     */
    private function fetchAllPages(string $baseUrl): array
    {
        $jobs = [];
        $seenIds = [];
        $page = 1;

        while ($page <= self::MAX_PAGES) {
            $response = Http::timeout(self::TIMEOUT_SECONDS)
                ->retry(3, 500, fn (\Throwable $exception): bool => $exception instanceof ConnectionException, false)
                ->get($baseUrl . '?' . http_build_query([
                    'content' => 'true',
                    'page' => $page,
                ]));

            if ($response->status() === 429) {
                throw new \RuntimeException('Greenhouse rate limit exceeded (429).');
            }
            if (! $response->successful()) {
                throw new \RuntimeException('Greenhouse request failed with status ' . $response->status() . '.');
            }

            $data = $response->json();

            if (! is_array($data) || ! isset($data['jobs']) || ! is_array($data['jobs'])) {
                throw new \RuntimeException('Malformed Greenhouse response.');
            }

            $newOnPage = 0;

            foreach ($data['jobs'] as $item) {
                if (! is_array($item)) {
                    continue;
                }

                $key = isset($item['id']) ? (string) $item['id'] : md5((string) json_encode($item));

                if (isset($seenIds[$key])) {
                    continue;
                }

                $seenIds[$key] = true;
                $jobs[] = $item;
                $newOnPage++;
            }

            $total = isset($data['meta']['total']) && is_numeric($data['meta']['total'])
                ? (int) $data['meta']['total']
                : null;

            if (count($data['jobs']) < self::PER_PAGE) {
                break;
            }
            if ($total !== null && count($jobs) >= $total) {
                break;
            }
            if ($newOnPage === 0) {
                break;
            }

            $page++;
        }

        return $jobs;
    }

    /**
     * @return array<string,mixed>
     */
    private function normalizeItem(array $item, JobSource $source): array
    {
        $metadata = is_array($item['metadata'] ?? null) ? $item['metadata'] : [];

        $employmentType = null;
        $remoteType = null;
        $country = null;

        // Custom job-board fields are exposed verbatim by Greenhouse. Only
        // explicitly supplied fields are mapped; nothing is inferred here.
        foreach ($metadata as $field) {
            if (! is_array($field)) {
                continue;
            }

            $name = strtolower(trim((string) ($field['name'] ?? '')));
            $value = $field['value'] ?? null;

            if (! is_scalar($value) || trim((string) $value) === '') {
                continue;
            }

            $value = trim((string) $value);

            if (str_contains($name, 'employment') || str_contains($name, 'job type')) {
                $employmentType = $value;
            } elseif (str_contains($name, 'workplace') || str_contains($name, 'remote work')) {
                $remoteType = $value;
            } elseif ($name === 'country' || str_contains($name, 'country')) {
                $country = $value;
            }
        }

        $location = $item['location']['name'] ?? null;

        return [
            'job_source_id' => $source->id,
            'title' => isset($item['title']) ? trim((string) $item['title']) : null,
            // Greenhouse exposes company_name on newer boards; otherwise the
            // import pipeline falls back to the configured source name.
            'company_name' => isset($item['company_name']) ? trim((string) $item['company_name']) : null,
            'description' => $this->htmlToText(is_string($item['content'] ?? null) ? $item['content'] : ''),
            'source_url' => $item['absolute_url'] ?? null,
            'external_id' => isset($item['id']) ? (string) $item['id'] : null,
            'location' => is_scalar($location) ? trim((string) $location) : null,
            'country' => $country,
            'employment_type' => $employmentType,
            'remote_type' => $remoteType,
            'application_deadline' => $item['application_deadline'] ?? null,
            'posted_at' => $item['updated_at'] ?? ($item['first_published'] ?? null),
        ];
    }

    /**
     * Convert Greenhouse's (sometimes double-encoded) job HTML to readable
     * plain text without inventing any content.
     */
    private function htmlToText(string $html): string
    {
        if (trim($html) === '') {
            return '';
        }

        $text = html_entity_decode($html, ENT_QUOTES | ENT_HTML5, 'UTF-8');

        // Some boards escape HTML entities a second time inside JSON.
        if (preg_match('/&(?:lt|gt|#60|#62);/i', $text)) {
            $text = html_entity_decode($text, ENT_QUOTES | ENT_HTML5, 'UTF-8');
        }

        $text = html_entity_decode(strip_tags($text), ENT_QUOTES | ENT_HTML5, 'UTF-8');

        return trim(preg_replace('/\s+/', ' ', $text) ?? '');
    }
}
