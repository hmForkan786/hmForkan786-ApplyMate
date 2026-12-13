<?php

namespace App\Services\SourceDiscovery;

use Illuminate\Support\Facades\Http;

/** HTTPS-only real web search provider. Requires owner-configured endpoint. */
class HttpSearchProvider implements SearchProvider
{
    public function search(string $query): array
    {
        $url = (string) (config('sources.search_url') ?? '');
        if ($url === '' || ((bool) config('sources.require_https', true) && ! str_starts_with($url, 'https://'))) {
            return [];
        }
        try {
            $response = Http::timeout((int) config('sources.search_timeout', 20))->get($url, ['q' => $query]);
        } catch (\Throwable) {
            return [];
        }
        if (! $response->successful()) {
            return [];
        }
        $data = $response->json();
        $results = is_array($data) ? ($data['results'] ?? []) : [];

        return is_array($results) ? array_values(array_filter($results, 'is_array')) : [];
    }

    public function descriptor(): array
    {
        return [
            'name' => 'http-search',
            'live' => true,
            'trusted_production_source' => false,
            'configured' => (string) (config('sources.search_url') ?? '') !== '',
        ];
    }
}
