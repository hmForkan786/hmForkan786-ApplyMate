<?php

namespace App\Services\JobImport\Contracts;

use App\Models\JobSource;

interface JobSourceAdapter
{
    /**
     * @return list<array<string,mixed>> normalized job data
     */
    public function fetch(JobSource $source): array;

    public function supports(string $type): bool;
}
