<?php

namespace App\Services;

use App\Models\JobSource;
use App\Models\SourceHealthCheck;

/** Bounded dry-run test connection for a source; never activates schedules. */
class SourceHealthService
{
    public function __construct(
        private SourceValidationService $validation,
        private SourceAdapterRegistry $registry,
        private SourceNormalizationService $normalizer,
        private SourceWorkerBridgeService $bridge,
        private SourceBrowserFetchService $browserFetch,
    ) {}

    /** @return array<string, mixed> */
    public function test(JobSource $source, array $spec): array
    {
        $method = (string) ($spec['integration_method'] ?? $source->integration_method ?: 'NONE');
        $valid = $this->registry->validate($method, $spec);
        if (! $valid['ok']) {
            return ['ok' => false, 'reason' => $valid['reason']];
        }

        $url = (string) ($spec['listing_url'] ?? $spec['feed_url'] ?? $spec['base_url'] ?? $spec['job_url'] ?? $source->canonical_url ?? '');
        $check = $this->validation->validate($url);
        if (! $check['ok']) {
            SourceHealthCheck::create([
                'user_id' => $source->user_id, 'job_source_id' => $source->id,
                'error' => substr((string) $check['reason'], 0, 255),
            ]);
            return $check;
        }

        $sample = [];
        $body = '';
        try {
            if (! empty($spec['fetch_via_browser'])) {
                // JavaScript-rendered listing: let the local Playwright worker
                // render the page, then extract from the rendered HTML.
                $rendered = $this->browserFetch->fetch((string) ($check['final_url'] ?? $url));
                if (! ($rendered['ok'] ?? false)) {
                    SourceHealthCheck::create([
                        'user_id' => $source->user_id,
                        'job_source_id' => $source->id,
                        'error' => substr('browser_fetch:' . (string) ($rendered['reason'] ?? 'failed'), 0, 255),
                    ]);

                    return ['ok' => false, 'reason' => (string) ($rendered['reason'] ?? 'browser_fetch_failed'),
                        'message' => 'Browser rendering failed.'];
                }
                $body = (string) $rendered['html'];
            } else {
                $fetched = $this->validation->fetchPinned((string) ($check['final_url'] ?? $url));
                if (! ($fetched['ok'] ?? false)) {
                    SourceHealthCheck::create([
                        'user_id' => $source->user_id, 'job_source_id' => $source->id,
                        'error' => substr((string) ($fetched['reason'] ?? 'request_failed'), 0, 255),
                    ]);

                    return $fetched;
                }
                $body = (string) $fetched['response']->body();
            }
            if (strlen($body) > 5242880) {
                return ['ok' => false, 'reason' => 'body_too_large',
                    'message' => 'Extraction body exceeds the 5 MB limit.'];
            }
            if (! empty($spec['use_worker'])) {
                $result = $this->bridge->submit($body, (array) ($spec['selectors'] ?? []), $url);
                if (! $result['ok']) {
                    SourceHealthCheck::create([
                        'user_id' => $source->user_id,
                        'job_source_id' => $source->id,
                        'error' => substr((string) ($result['reason'] ?? 'bridge_failed'), 0, 255),
                    ]);

                    return ['ok' => false, 'reason' => $result['reason'], 'message' => $result['message']];
                }
                $sample = $result['items'];
            } else {
                $sample = $this->extractSample($body, $method);
            }
        } catch (\Throwable) {
            $sample = [];
        }
        $normalized = [];
        foreach (array_slice($sample, 0, 10) as $item) {
            $candidate = $this->normalizer->normalize($item, $source);
            if (! empty($candidate['title']) && ! empty($candidate['company_name'])) {
                $normalized[] = $candidate;
            }
        }
        $duplicates = 0;
        foreach ($normalized as $item) {
            if ($this->normalizer->check($item)['status'] === 'duplicate') {
                $duplicates++;
            }
        }

        $record = SourceHealthCheck::create([
            'user_id' => $source->user_id,
            'job_source_id' => $source->id,
            'http_status' => 200,
            'final_url' => $check['final_url'] ?? $url,
            'latency_ms' => (int) ($check['latency_ms'] ?? 0),
            'sample_count' => count($normalized),
            'normalization_ok' => count($normalized) > 0,
            'duplicate_count' => $duplicates,
        ]);
        $source->update(['last_attempted_sync_at' => now(), 'health_status' => count($normalized) > 0 ? 'HEALTHY' : 'DEGRADED']);

        return [
            'ok' => count($normalized) > 0,
            'http_status' => 200,
            'final_url' => $check['final_url'] ?? $url,
            'latency_ms' => $record->latency_ms,
            'integration_method' => $method,
            'sample_count' => count($normalized),
            'normalization_ok' => $record->normalization_ok,
            'duplicate_count' => $duplicates,
            'health_check_id' => $record->id,
        ];
    }

    /** @return list<array<string, mixed>> */
    private function extractSample(string $body, string $method): array
    {
        if ($method === 'RSS_XML') {
            $xml = @simplexml_load_string($body, 'SimpleXMLElement', LIBXML_NONET);
            if ($xml === false) {
                return [];
            }
            $items = [];
            foreach ($xml->channel->item as $item) {
                $items[] = ['title' => (string) $item->title, 'description' => (string) $item->description,
                    'source_url' => (string) $item->link, 'company_name' => (string) ($item->company ?? 'Feed Source')];
                if (count($items) >= 10) {
                    break;
                }
            }

            return $items;
        }
        $jobs = [];
        if (preg_match_all('/<a[^>]+href=["\']([^"\']+)["\'][^>]*>(.*?)<\/a>/is', $body, $matches, PREG_SET_ORDER)) {
            foreach ($matches as $match) {
                $title = trim(strip_tags($match[2]));
                if ($title !== '' && str_contains(mb_strtolower($title), 'job')) {
                    $jobs[] = ['title' => $title, 'company_name' => 'HTML Source',
                        'description' => $title, 'source_url' => $match[1]];
                    if (count($jobs) >= 10) {
                        break;
                    }
                }
            }
        }

        return $jobs;
    }
}
