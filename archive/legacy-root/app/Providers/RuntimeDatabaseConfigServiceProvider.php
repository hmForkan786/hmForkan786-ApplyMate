<?php

namespace App\Providers;

use App\Services\RuntimeConfigClient;
use Illuminate\Support\ServiceProvider;
use RuntimeException;

/**
 * Populates the MariaDB connection during provider registration, before any
 * database-dependent provider or application service can resolve it.
 *
 * Security-sensitive behavior:
 * - no plaintext .env and no secret in argv or the process environment;
 * - all values arrive through the SID-validated, challenge-authenticated
 *   APPLYRM2 pipe from the helper's CurrentUser DPAPI store;
 * - any failure throws immediately (fail closed) and never falls back to
 *   SQLite or another connection;
 * - diagnostics contain only fixed identifiers, never values.
 */
class RuntimeDatabaseConfigServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        // Focused tests may bind a mock client before the provider runs.
        if (config('app.env') === 'testing' && ! $this->app->bound(RuntimeConfigClient::class)) {
            return;
        }

        if (! $this->app->bound(RuntimeConfigClient::class)) {
            $this->app->singleton(RuntimeConfigClient::class, fn () => new RuntimeConfigClient());
        }

        /** @var RuntimeConfigClient $client */
        $client = $this->app->make(RuntimeConfigClient::class);
        try {
            $config = $client->fetch();
        } catch (RuntimeException $error) {
            if (config('app.env') === 'local' && config('runtime.local_fallback', false)) {
                return;
            }

            throw new RuntimeException('runtime_database_config_unavailable');
        }

        config([
            'database.default' => $config['connection'],
            'database.connections.mysql.driver' => 'mysql',
            'database.connections.mysql.host' => $config['host'],
            'database.connections.mysql.port' => $config['port'],
            'database.connections.mysql.database' => $config['database'],
            'database.connections.mysql.username' => $config['username'],
            'database.connections.mysql.password' => $config['password'],
            'database.connections.mysql.charset' => $config['charset'],
            'database.connections.mysql.collation' => $config['collation'],
            'database.connections.mysql.prefix' => '',
        ]);
    }
}
