<?php

namespace App\Services\Update;

use App\Contracts\UpdateSourceProvider;
use InvalidArgumentException;

class UpdateProviderFactory
{
    public function make(?string $name = null): UpdateSourceProvider
    {
        return match ($name ?: (string) config('updates.provider', 'local-fixture')) {
            'local-fixture' => new LocalFixtureUpdateProvider(),
            'remote' => new RemoteUpdateProvider(),
            default => throw new InvalidArgumentException('Unknown update provider.'),
        };
    }
}
