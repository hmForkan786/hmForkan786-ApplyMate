<?php

namespace App\Services;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\JobSourceProvenance;
use App\Models\SourceAdapterVersion;
use App\Models\SourceIntegration;
use App\Models\SourceSyncRun;
use Illuminate\Support\Facades\Cache;

/** Bounded, locked synchronization with immutable provenance records. */
class SourceSyncService
{
    public function __construct(
        private SourceNormalizationService $normalizer,
        private SourceHealthService $health,
        private SourceAdapterSpecValidator $specValidator,
        private SourceValidationService $validation,
        private SourceBrowserFetchService $browserFetch,
    ) {}

    /** @return array<string, mixed> */
    public function sync(JobSource $source): array
    {
        $lock = Cache::lock('source-sync:' . $source->id, 300);
        if (! $lock->get()) {
            return ['ok' => false, 'reason' => 'sync_already_running'];
        }

        $run = SourceSyncRun::create([
            'user_id' => $source->user_id, 'job_source_id' => $source->id, 'status' => 'running',
        ]);
        $start = microtime(true);
        $fetched = 0;
        $created = 0;
        $deduped = 0;

        try {
            if ($source->lifecycle_status !== 'CONNECTED') {
                throw new \RuntimeException('source_not_connected');
            }
            $url = (string) ($source->canonical_url ?: $source->base_url ?: '');
            $integration = SourceIntegration::where('job_source_id', $source->id)
                ->where('user_id', $source->user_id)->latest()->first();
            $spec = is_array($integration?->config) ? $integration->config : [];
            $spec['integration_method'] = $source->integration_method;
            $check = $this->health->test($source, $spec);
            if (! ($check['ok'] ?? false)) {
                throw new \RuntimeException('test_connection_failed');
            }
            $checked = $this->validation->validate($url);
            if (! ($checked['ok'] ?? false)) {
                throw new \RuntimeException('unsafe_source_url:' . ($checked['reason'] ?? 'unknown'));
            }
            if (! empty($spec['fetch_via_browser'])) {
                // JavaScript-rendered listing: render in the local Playwright
                // worker (it re-applies its own SSRF guard per request).
                $rendered = $this->browserFetch->fetch((string) ($checked['final_url'] ?? $url));
                if (! ($rendered['ok'] ?? false)) {
                    throw new \RuntimeException('browser_fetch_failed:' . ($rendered['reason'] ?? 'unknown'));
                }
                $body = (string) $rendered['html'];
            } else {
                $document = $this->validation->fetchPinned((string) ($checked['final_url'] ?? $url));
                if (! ($document['ok'] ?? false)) {
                    throw new \RuntimeException('fetch_failed:' . ($document['reason'] ?? 'unknown'));
                }
                $body = (string) $document['response']->body();
            }
            if (strlen($body) > 5242880) {
                throw new \RuntimeException('body_too_large');
            }
            $method = (string) $source->integration_method;
            foreach ($this->extractItems($body, $method, $integration) as $item) {
                $fetched++;
                $normalized = $this->normalizer->normalize($item, $source);
                $decision = $this->normalizer->check($normalized);
                if (($decision['status'] ?? 'unique') === 'duplicate') {
                    $deduped++;
                    continue;
                }
                $job = JobListing::create($normalized);
                JobSourceProvenance::create([
                    'user_id' => $source->user_id,
                    'job_listing_id' => $job->id,
                    'job_source_id' => $source->id,
                    'original_source_url' => $url,
                    'original_job_url' => $normalized['source_url'] ?? null,
                    'source_job_external_id' => $normalized['external_id'] ?? null,
                    'discovered_at' => now(),
                    'last_checked_at' => now(),
                    'extraction_method' => $source->integration_method,
                    'adapter_version' => '1',
                    'evidence_reference' => hash('sha256', mb_substr($body, 0, 4096)),
                    'extraction_status' => 'extracted',
                ]);
                $created++;
            }
            $run->update(['status' => 'completed']);
            $source->update([
                'last_successful_sync_at' => now(),
                'last_attempted_sync_at' => now(),
                'health_status' => 'HEALTHY',
                'health_score' => 100,
                'discovered_jobs_count' => (int) $source->jobListings()->count(),
            ]);
        } catch (\Throwable $e) {
            $run->update(['status' => 'failed', 'error_summary' => substr($e->getMessage(), 0, 500)]);
            $source->update(['health_status' => 'FAILING', 'last_attempted_sync_at' => now()]);
            $result = ['ok' => false, 'reason' => $e->getMessage()];
        } finally {
            $lock->release();
        }

        $run->update([
            'items_fetched' => $fetched, 'items_created' => $created, 'items_deduped' => $deduped,
            'duration_ms' => (int) round((microtime(true) - $start) * 1000),
        ]);

        return $result ?? ['ok' => true, 'run_id' => $run->id, 'fetched' => $fetched, 'created' => $created, 'deduped' => $deduped];
    }

    /** @return list<array<string, mixed>> */
    private function extractItems(string $body, string $method, ?SourceIntegration $integration = null): array
    {
        if ($method === 'APPROVED_HTML' && $integration !== null) {
            $approved = SourceAdapterVersion::where('source_integration_id', $integration->id)
                ->where('user_id', $integration->user_id)
                ->where('approved', true)
                ->where('enabled', true)
                ->latest()->first();

            return $approved
                ? $this->specValidator->extractItems((array) $approved->spec, $body)
                : [];
        }
        if ($method === 'RSS_XML') {
            $xml = @simplexml_load_string($body, 'SimpleXMLElement', LIBXML_NONET);
            if ($xml === false) {
                return [];
            }
            $items = [];
            foreach ($xml->channel->item as $item) {
                $items[] = ['title' => (string) $item->title, 'description' => (string) $item->description,
                    'source_url' => (string) $item->link, 'company_name' => 'Feed Source'];
            }

            return $items;
        }

        return []; // Unapproved HTML and unconfigured API methods never yield jobs.
    }
}
