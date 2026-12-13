<?php

namespace App\Contracts;

interface UpdateSourceProvider
{
    /** Return a validated update manifest, or null when no update source is configured. */
    public function fetchManifest(): ?array;

    /** @return array<string, mixed> Non-secret descriptor for UI/audit display. */
    public function descriptor(): array;
}
