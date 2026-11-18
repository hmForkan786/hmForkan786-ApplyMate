<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/**
 * Ashby public Job Posting API adapter.
 *
 * Uses the credential-free, documented public endpoint:
 *   https://api.ashbyhq.com/posting-api/job-board/{boardName}
 * Only the board name (jobs.ashbyhq.com/{boardName}) is configurable; the API
 * host is fixed so requests cannot be redirected to internal addresses.
 */
class AshbyAdapter implements JobSourceAdapter
{
    private const TIMEOUT_SECONDS = 15;

    public function supports(string $type): bool
    {
        return $type === 'ashby';
    }

    /**
     * @return list<array<string,mixed>>
     */
    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $board = $config['board_name'] ?? null;

        if (! is_string($board) || preg_match('/^[A-Za-z0-9._-]{1,200}$/', $board) !== 1) {
            throw new \RuntimeException('Missing or invalid Ashby board name.');
        }

        $url = 'https://api.ashbyhq.com/posting-api/job-board/' . $board . '?includeCompensation=true';

        $response = Http::timeout(self::TIMEOUT_SECONDS)
            ->retry(3, 500, fn (\Throwable $exception): bool => $exception instanceof ConnectionException, false)
            ->get($url);

        if ($response->status() === 429) {
            throw new \RuntimeException('Ashby rate limit exceeded (429).');
        }
        if (! $response->successful()) {
            throw new \RuntimeException('Ashby request failed with status ' . $response->status() . '.');
        }

        $data = $response->json();

        if (! is_array($data) || ! isset($data['jobs']) || ! is_array($data['jobs'])) {
            throw new \RuntimeException('Malformed Ashby response.');
        }

        $items = [];

        foreach ($data['jobs'] as $item) {
            if (! is_array($item)) {
                continue;
            }

            // Unlisted postings must not be treated as public listings.
            if (($item['isListed'] ?? true) === false) {
                continue;
            }

            $items[] = $this->normalizeItem($item, $source);
        }

        return $items;
    }

    /**
     * Map a single Ashby posting to the import pipeline's normalized shape.
     * Only fields explicitly present in the response are populated.
     *
     * @return array<string,mixed>
     */
    private function normalizeItem(array $item, JobSource $source): array
    {
        $location = is_scalar($item['location'] ?? null) ? trim((string) $item['location']) : null;

        $country = null;
        $address = $item['address']['postalAddress'] ?? null;
        if (is_array($address) && is_scalar($address['addressCountry'] ?? null)) {
            $country = trim((string) $address['addressCountry']) ?: null;
        }

        // Prefer plain-text description; fall back to stripping provided HTML.
        $description = '';
        if (is_string($item['descriptionPlain'] ?? null) && trim($item['descriptionPlain']) !== '') {
            $description = trim(preg_replace('/\s+/', ' ', $item['descriptionPlain']) ?? '');
        } elseif (is_string($item['descriptionHtml'] ?? null) && trim($item['descriptionHtml']) !== '') {
            $description = $this->htmlToText($item['descriptionHtml']);
        }

        // Workplace type is explicit; remote flag is a secondary hint only.
        $remoteType = is_scalar($item['workplaceType'] ?? null) ? trim((string) $item['workplaceType']) : null;
        if ($remoteType === null && ($item['isRemote'] ?? null) === true) {
            $remoteType = 'Remote';
        }

        return [
            'job_source_id' => $source->id,
            'title' => isset($item['title']) ? trim((string) $item['title']) : null,
            'description' => $description,
            'source_url' => $item['jobUrl'] ?? ($item['applyUrl'] ?? null),
            'external_id' => isset($item['id']) ? (string) $item['id'] : null,
            'location' => $location,
            'country' => $country,
            'employment_type' => is_scalar($item['employmentType'] ?? null) ? trim((string) $item['employmentType']) : null,
            'remote_type' => $remoteType,
            'posted_at' => $item['publishedAt'] ?? null,
        ];
    }

    private function htmlToText(string $html): string
    {
        $text = html_entity_decode(strip_tags($html), ENT_QUOTES | ENT_HTML5, 'UTF-8');

        return trim(preg_replace('/\s+/', ' ', $text) ?? '');
    }
}
