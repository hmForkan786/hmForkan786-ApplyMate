<?php

namespace App\Providers;

use App\Services\RuntimeWorkerHmacSecretService;
use Illuminate\Support\ServiceProvider;

/** Applies the protected per-installation bridge secret to runtime config. */
class RuntimeWorkerHmacServiceProvider extends ServiceProvider
{
    public function boot(RuntimeWorkerHmacSecretService $secrets): void
    {
        if (app()->environment('testing')) {
            return;
        }
        $secret = $secrets->resolve();
        if ($secret === null) {
            return;
        }
        config([
            'services.source_worker.secret' => $secret,
            'services.worker_hmac_secret' => $secret,
        ]);
    }
}
