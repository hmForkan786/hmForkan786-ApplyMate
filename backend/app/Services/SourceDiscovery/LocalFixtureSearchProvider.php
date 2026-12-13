<?php

namespace App\Services\SourceDiscovery;

use Illuminate\Support\Facades\File;

/** Development-only provider; results are explicitly labeled as fixtures. */
class LocalFixtureSearchProvider implements SearchProvider
{
    public function search(string $query): array
    {
        $path = (string) (config('sources.fixture_path') ?? '');
        if ($path === '' || ! File::isFile($path)) {
            return [];
        }
        $data = json_decode((string) File::get($path), true);
        if (! is_array($data)) {
            return [];
        }
        $results = $data['results'] ?? $data;

        return is_array($results) ? array_values(array_filter($results, 'is_array')) : [];
    }

    public function descriptor(): array
    {
        return ['name' => 'local-fixture', 'live' => false, 'trusted_production_source' => false];
    }
}
