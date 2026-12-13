<?php

namespace App\Services\Update;

use App\Contracts\UpdateSourceProvider;
use Illuminate\Support\Facades\File;

/** Local, non-network update source for development and isolated acceptance. */
class LocalFixtureUpdateProvider implements UpdateSourceProvider
{
    public function fetchManifest(): ?array
    {
        $path = (string) (config('updates.local_manifest_path') ?? '');
        if ($path === '' || ! File::exists($path) || ! File::isFile($path)) {
            return null;
        }

        $manifest = json_decode((string) File::get($path), true);

        return is_array($manifest) ? $manifest : null;
    }

    public function descriptor(): array
    {
        return [
            'name' => 'local-fixture',
            'trusted_production_source' => false,
            'network' => false,
            'note' => 'Development-only or explicitly configured local update source.',
        ];
    }
}
