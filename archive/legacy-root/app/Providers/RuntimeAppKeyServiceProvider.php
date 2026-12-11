<?php

namespace App\Providers;

use App\Services\PipeRuntimeAppKeyClient;
use App\Services\RuntimeAppKeyClient;
use Illuminate\Support\ServiceProvider;
use RuntimeException;

/**
 * Loads the protected APP_KEY before the encrypter singleton is resolved.
 * No plaintext key is logged, persisted, or exposed through the environment.
 */
class RuntimeAppKeyServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        // Focused tests bind a mock client before invoking this provider.
        // Otherwise PHPUnit's application bootstrap must not open a helper pipe.
        $environment = config('app.env');
        if ($environment === 'testing' && ! $this->app->bound(RuntimeAppKeyClient::class)) {
            return;
        }

        if (! $this->app->bound(RuntimeAppKeyClient::class)) {
            $this->app->singleton(RuntimeAppKeyClient::class, function () {
                return new PipeRuntimeAppKeyClient();
            });
        }

        // Allow the checked-in local .env APP_KEY when developing without the
        // packaged Runtime Manager. Production remains fail-closed.
        if ($environment === 'local' && config('runtime.local_fallback', false)) {
            if (is_string(config('app.key')) && config('app.key') !== '') {
                return;
            }
        }

        $configCache = base_path('bootstrap').DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php';
        if (file_exists($configCache)) {
            throw new RuntimeException('app_config_cache_present');
        }

        /** @var RuntimeAppKeyClient $client */
        $client = $this->app->make(RuntimeAppKeyClient::class);
        $key = $client->currentKey();
        config(['app.key' => $key]);

        $previous = $client->previousKey();
        if ($previous !== null) {
            config(['app.previous_keys' => [$previous]]);
        }
    }
}
