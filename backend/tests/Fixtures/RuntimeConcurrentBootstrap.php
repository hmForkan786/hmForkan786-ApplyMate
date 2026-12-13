<?php

// Standalone fixture for the focused concurrent-bootstrap test. It intentionally
// prints only fixed status markers: no key, password, token or pipe detail.

require __DIR__.'/../../vendor/autoload.php';

use App\Providers\RuntimeAppKeyServiceProvider;
use App\Providers\RuntimeDatabaseConfigServiceProvider;
use App\Services\RuntimeAppKeyClient;
use App\Services\RuntimeConfigClient;
use Illuminate\Config\Repository;
use Illuminate\Foundation\Application;

final class ConcurrentFixtureAppKeyClient implements RuntimeAppKeyClient
{
    public function currentKey(): string
    {
        return 'base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA';
    }

    public function previousKey(): ?string
    {
        return null;
    }
}

final class ConcurrentFixtureConfigClient extends RuntimeConfigClient
{
    /** @return array<string, mixed> */
    public function fetch(): array
    {
        return [
            'connection' => 'mysql',
            'host' => '127.0.0.1',
            'port' => 3308,
            'database' => 'applymate',
            'username' => 'applymate_app',
            'password' => 'fixture-password-not-real',
            'charset' => 'utf8mb4',
            'collation' => 'utf8mb4_unicode_ci',
        ];
    }
}

$base = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-concurrent-bootstrap-'.bin2hex(random_bytes(6));
mkdir($base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache', 0777, true);
$app = new Application($base);
$app->instance('config', new Repository([
    'app' => ['env' => 'production'],
    'runtime' => ['local_fallback' => false],
]));
$app->instance(RuntimeConfigClient::class, new ConcurrentFixtureConfigClient());
$app->instance(RuntimeAppKeyClient::class, new ConcurrentFixtureAppKeyClient());

(new RuntimeDatabaseConfigServiceProvider($app))->register();
(new RuntimeAppKeyServiceProvider($app))->register();

$ok = config('database.default') === 'mysql'
    && config('database.connections.mysql.port') === 3308
    && config('app.key') !== null
    && config('app.key') !== '';

echo $ok
    ? "runtime_config=ok app_key=ok port=3308\n"
    : "runtime_config=failed app_key=failed\n";

@unlink($base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php');
@rmdir($base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache');
@rmdir($base.DIRECTORY_SEPARATOR.'bootstrap');
@rmdir($base);
