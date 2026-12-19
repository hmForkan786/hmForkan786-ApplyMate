<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use App\Services\JobImport\UrlSafety;
use App\Services\SourceValidationService;

class RssAdapter implements JobSourceAdapter
{
    public function supports(string $type): bool
    {
        return in_array($type, ['rss', 'atom', 'feed'], true);
    }

    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $url = $config['feed_url'] ?? $source->base_url;
        if (! $url || ! UrlSafety::isSafe($url)) {
            throw new \RuntimeException('Unsafe or missing feed URL.');
        }

        // Fetch through the IP-pinned SSRF-safe client, not an unpinned
        // second lookup that could be rebound between check and connect.
        $result = app(SourceValidationService::class)->fetchPinned((string) $url);
        if (! ($result['ok'] ?? false) || ! isset($result['response'])) {
            throw new \RuntimeException('Feed request failed safely.');
        }
        $response = $result['response'];
        if (! $response->successful()) {
            throw new \RuntimeException('Feed request failed: ' . $response->status());
        }

        $xml = @simplexml_load_string($response->body());
        if ($xml === false) {
            throw new \RuntimeException('Invalid feed XML.');
        }

        $jobs = [];

        // RSS 2.0
        foreach ($xml->channel->item ?? [] as $item) {
            $jobs[] = $this->normalizeItem($item, $source);
        }
        // Atom
        foreach ($xml->entry ?? [] as $entry) {
            $jobs[] = $this->normalizeEntry($entry, $source);
        }

        return $jobs;
    }

    private function normalizeItem(\SimpleXMLElement $item, JobSource $source): array
    {
        return [
            'job_source_id' => $source->id,
            'title' => (string) $item->title,
            'company_name' => (string) ($item->{'dc:creator'} ?? $source->name),
            'description' => (string) $item->description,
            'source_url' => (string) $item->link,
            'external_id' => (string) ($item->guid ?? $item->link),
            'posted_at' => (string) $item->pubDate ?: null,
        ];
    }

    private function normalizeEntry(\SimpleXMLElement $entry, JobSource $source): array
    {
        $link = '';
        foreach ($entry->link as $l) {
            $link = (string) ($l['href'] ?? $l);
            if ($link) {
                break;
            }
        }

        return [
            'job_source_id' => $source->id,
            'title' => (string) $entry->title,
            'company_name' => (string) ($entry->author->name ?? $source->name),
            'description' => (string) $entry->summary,
            'source_url' => $link,
            'external_id' => (string) ($entry->id ?? $link),
            'posted_at' => (string) $entry->published ?: null,
        ];
    }
}
