<?php

namespace App\Services;

use App\Models\SourceDiscoveryResult;
use App\Services\SourceDiscovery\HttpSearchProvider;
use App\Services\SourceDiscovery\LocalFixtureSearchProvider;
use App\Services\SourceDiscovery\SearchProvider;

/** Real search-provider backed discovery. Never fabricates URLs from model memory. */
class SourceDiscoveryService
{
    public function __construct(private SourceValidationService $validation) {}

    public function provider(): SearchProvider
    {
        return match ((string) config('sources.search_provider', 'local-fixture')) {
            'http' => new HttpSearchProvider(),
            default => new LocalFixtureSearchProvider(),
        };
    }

    /** @return array<string, mixed> */
    public function discover(int $userId, string $query): array
    {
        $query = trim($query);
        if ($query === '' || mb_strlen($query) > 500) {
            return ['ok' => false, 'reason' => 'invalid_query'];
        }
        $provider = $this->provider();
        $results = $provider->search($query);
        $records = [];

        foreach ($results as $item) {
            $url = (string) ($item['url'] ?? '');
            $evidence = $item['evidence_urls'] ?? ($url !== '' ? [$url] : []);
            if (! is_array($evidence) || $evidence === []) {
                continue; // No evidence means no discovery record.
            }
            $check = $this->validation->checkUrl($url);
            if (! $check['ok']) {
                continue;
            }
            $existing = SourceDiscoveryResult::where('user_id', $userId)->where('url', $url)->first();
            if ($existing) {
                $records[] = $existing;
                continue;
            }
            $rank = (int) ($item['rank'] ?? 0);
            $score = max(1, min(100, 100 - ($rank > 0 ? ($rank - 1) * 10 : 0)));
            $records[] = SourceDiscoveryResult::create([
                'user_id' => $userId,
                'website_name' => mb_substr((string) ($item['name'] ?? parse_url($url, PHP_URL_HOST) ?: 'Unknown'), 0, 255),
                'url' => $url,
                'description' => isset($item['description']) ? mb_substr((string) $item['description'], 0, 2000) : null,
                'source_category' => isset($item['category']) ? (string) $item['category'] : null,
                'country_region' => isset($item['country_region']) ? (string) $item['country_region'] : null,
                'search_query' => $query,
                'discovered_at' => now(),
                'evidence_urls' => array_values(array_map('strval', $evidence)),
                'verification_status' => 'UNVERIFIED',
                'confidence_score' => $score,
                'confidence_basis' => 'search rank=' . $rank . '; evidence URL present; SSRF-safe URL',
                'decision' => 'PENDING',
            ]);
        }

        return ['ok' => true, 'provider' => $provider->descriptor(), 'count' => count($records), 'results' => $records];
    }

    /** @return array<string, mixed> */
    public function decide(int $userId, int $resultId, string $decision): array
    {
        if (! in_array($decision, ['APPROVED', 'REJECTED', 'SAVED'], true)) {
            return ['ok' => false, 'reason' => 'invalid_decision'];
        }
        $record = SourceDiscoveryResult::where('id', $resultId)->where('user_id', $userId)->firstOrFail();
        $record->update(['decision' => $decision]);

        return ['ok' => true, 'decision' => $record->decision];
    }
}
