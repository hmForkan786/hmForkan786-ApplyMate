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
        // Hosted/cPanel deployments do not have the Windows DPAPI helper.
        // The worker bridge stays unconfigured/fail-closed unless explicitly
        // configured through environment variables.
        if (config('runtime.hosted_mode', false)) {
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
