<?php

namespace App\Services\JobImport;

use App\Services\JobImport\Adapters\AshbyAdapter;
use App\Services\JobImport\Adapters\GreenhouseAdapter;
use App\Services\JobImport\Adapters\JsonApiAdapter;
use App\Services\JobImport\Adapters\LeverAdapter;
use App\Services\JobImport\Adapters\RssAdapter;
use App\Services\JobImport\Adapters\WorkableAdapter;
use App\Services\JobImport\Contracts\JobSourceAdapter;

class JobSourceAdapterFactory
{
    public static function for(string $type): ?JobSourceAdapter
    {
        foreach ([new RssAdapter(), new JsonApiAdapter(), new GreenhouseAdapter(), new LeverAdapter(), new AshbyAdapter(), new WorkableAdapter()] as $adapter) {
            if ($adapter->supports($type)) {
                return $adapter;
            }
        }

        return null;
    }
}
