<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/**
 * Official Lever public Postings API adapter.
 *
 * Reads one company's published postings from the credential-free public
 * endpoint. Only the public site slug is configurable; the API host is fixed.
 */
class LeverAdapter implements JobSourceAdapter
{
    private const LIMIT = 100;

    private const MAX_PAGES = 50;

    private const TIMEOUT_SECONDS = 15;

    public function supports(string $type): bool
    {
        return $type === 'lever';
    }

    /**
     * @return list<array<string,mixed>>
     */
    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $company = $config['company'] ?? null;

        if (! is_string($company) || preg_match('/^[A-Za-z0-9._-]{1,200}$/', $company) !== 1) {
            throw new \RuntimeException('Missing or invalid Lever company slug.');
        }

        $baseUrl = 'https://api.lever.co/v0/postings/' . $company;
        $items = $this->fetchAllPages($baseUrl);

        return array_map(
            fn (array $item): array => $this->normalizeItem($item, $source),
            $items,
        );
    }

    /**
     * Lever pages with skip/limit and returns a plain array, so pagination ends
     * when a short page (or an empty page) is reached.
     *
     * @return list<array<string,mixed>>
     */
    private function fetchAllPages(string $baseUrl): array
    {
        $jobs = [];
        $skip = 0;

        for ($page = 0; $page < self::MAX_PAGES; $page++) {
            $response = Http::timeout(self::TIMEOUT_SECONDS)
                ->retry(3, 500, fn (\Throwable $exception): bool => $exception instanceof ConnectionException, false)
                ->get($baseUrl . '?' . http_build_query([
                    'mode' => 'json',
                    'limit' => self::LIMIT,
                    'skip' => $skip,
                ]));

            if ($response->status() === 429) {
                throw new \RuntimeException('Lever rate limit exceeded (429).');
            }
            if (! $response->successful()) {
                throw new \RuntimeException('Lever request failed with status ' . $response->status() . '.');
            }

            $data = $response->json();

            if (! is_array($data)) {
                throw new \RuntimeException('Malformed Lever response.');
            }

            $batch = array_values(array_filter($data, 'is_array'));

            if ($batch === []) {
                break;
            }

            foreach ($batch as $item) {
                $jobs[] = $item;
            }

            // A full page means there may be more; a short page means the end.
            if (count($batch) < self::LIMIT) {
                break;
            }

            $skip += count($batch);
        }

        return $jobs;
    }

    /**
     * @return array<string,mixed>
     */
    private function normalizeItem(array $item, JobSource $source): array
    {
        $categories = is_array($item['categories'] ?? null) ? $item['categories'] : [];

        $salary = is_array($item['salaryRange'] ?? null) ? $item['salaryRange'] : [];

        $createdAt = isset($item['createdAt']) && is_numeric($item['createdAt'])
            ? (int) ((int) $item['createdAt'] / 1000)
            : null;

        return [
            'job_source_id' => $source->id,
            'title' => isset($item['text']) ? trim((string) $item['text']) : null,
            'description' => $this->description($item),
            'source_url' => $item['hostedUrl'] ?? ($item['applyUrl'] ?? null),
            'external_id' => isset($item['id']) ? (string) $item['id'] : null,
            'location' => isset($categories['location']) ? trim((string) $categories['location']) : null,
            'country' => isset($item['country']) ? strtoupper(trim((string) $item['country'])) : null,
            'employment_type' => isset($categories['commitment']) ? trim((string) $categories['commitment']) : null,
            'remote_type' => $item['workplaceType'] ?? null,
            'salary_min' => isset($salary['min']) && is_numeric($salary['min']) ? (int) $salary['min'] : null,
            'salary_max' => isset($salary['max']) && is_numeric($salary['max']) ? (int) $salary['max'] : null,
            'salary_currency' => isset($salary['currency']) ? strtoupper(trim((string) $salary['currency'])) : null,
            'salary_period' => isset($salary['interval']) ? strtolower(trim((string) $salary['interval'])) : null,
            'posted_at' => $createdAt ? date('Y-m-d H:i:s', $createdAt) : null,
        ];
    }

    /**
     * Prefer Lever's plain-text description fields and only fall back to HTML
     * stripping when the official plain text is absent.
     */
    private function description(array $item): string
    {
        foreach (['descriptionPlain', 'openingPlain', 'descriptionBodyPlain', 'additionalPlain'] as $key) {
            if (is_string($item[$key] ?? null) && trim($item[$key]) !== '') {
                return trim(preg_replace('/\s+/', ' ', $item[$key]) ?? '');
            }
        }

        foreach (['description', 'opening', 'additional'] as $key) {
            if (is_string($item[$key] ?? null) && trim($item[$key]) !== '') {
                return $this->htmlToText($item[$key]);
            }
        }

        foreach ($item['lists'] ?? [] as $list) {
            if (! is_array($list) || ! is_string($list['content'] ?? null) || trim($list['content']) === '') {
                continue;
            }

            return $this->htmlToText($list['content']);
        }

        return '';
    }

    private function htmlToText(string $html): string
    {
        $text = html_entity_decode(strip_tags($html), ENT_QUOTES | ENT_HTML5, 'UTF-8');

        return trim(preg_replace('/\s+/', ' ', $text) ?? '');
    }
}
