<?php

namespace App\Services\Update;

use App\Contracts\UpdateSourceProvider;
use Illuminate\Support\Facades\Http;

/** HTTPS-only update discovery provider. No endpoint is invented by default. */
class RemoteUpdateProvider implements UpdateSourceProvider
{
    public function fetchManifest(): ?array
    {
        $source = (string) (config('updates.release_source_url') ?? '');
        if ($source === '') {
            return null;
        }
        if ((bool) config('updates.require_https', true) && ! str_starts_with($source, 'https://')) {
            return null;
        }

        try {
            $response = Http::timeout((int) config('updates.download_timeout_seconds', 60))
                ->withoutRedirecting()
                ->get($source);
        } catch (\Throwable) {
            return null;
        }
        if (! $response->successful()) {
            return null;
        }
        $manifest = $response->json();

        return is_array($manifest) ? $manifest : null;
    }

    public function descriptor(): array
    {
        $source = (string) (config('updates.release_source_url') ?? '');

        return [
            'name' => 'remote',
            'trusted_production_source' => false,
            'network' => true,
            'https_required' => (bool) config('updates.require_https', true),
            'source_configured' => $source !== '',
            'note' => 'Production trust requires owner-provisioned source and signing (D-11).',
        ];
    }
}
