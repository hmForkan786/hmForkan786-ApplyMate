<?php

namespace App\Providers;

use App\Services\AppKeyFormat;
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

        // Hosted/cPanel deployments use the standard .env APP_KEY. Fail closed
        // if it is missing or malformed; never fall back to the Runtime Manager
        // pipe in this mode. Config caching is allowed here.
        if (config('runtime.hosted_mode', false)) {
            // `php artisan key:generate` must be able to boot before APP_KEY
            // exists; every other command/request requires a valid key.
            $argv = $_SERVER['argv'] ?? [];
            if (is_array($argv) && in_array('key:generate', $argv, true)) {
                return;
            }

            $key = config('app.key');
            if (! $this->validHostedKey($key)) {
                throw new RuntimeException('app_key_missing_or_invalid');
            }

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

    /**
     * Hosted mode uses the standard Laravel .env APP_KEY. The runtime pipe
     * uses the unpadded 43-char form while `php artisan key:generate` emits
     * the equivalent padded 44-char form; accept both canonical encodings.
     */
    private function validHostedKey(mixed $key): bool
    {
        if (! is_string($key) || $key === '') {
            return false;
        }

        if (AppKeyFormat::valid($key)) {
            return true;
        }

        if (! str_starts_with($key, 'base64:')) {
            return false;
        }

        $encoded = substr($key, 7);
        $decoded = base64_decode($encoded, true);

        return $decoded !== false
            && strlen($decoded) === 32
            && $encoded === base64_encode($decoded);
    }
}
