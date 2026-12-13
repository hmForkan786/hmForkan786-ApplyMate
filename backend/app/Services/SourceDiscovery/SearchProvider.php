<?php

namespace App\Services\SourceDiscovery;

interface SearchProvider
{
    /** @return list<array<string, mixed>> */
    public function search(string $query): array;

    /** @return array<string, mixed> */
    public function descriptor(): array;
}
