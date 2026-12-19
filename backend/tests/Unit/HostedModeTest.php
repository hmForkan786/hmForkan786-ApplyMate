<?php

namespace Tests\Unit;

use App\Http\Middleware\TrackRuntimeActivity;
use App\Providers\RuntimeAppKeyServiceProvider;
use App\Providers\RuntimeDatabaseConfigServiceProvider;
use App\Services\RuntimeConfigClient;
use Illuminate\Config\Repository;
use Illuminate\Container\Container;
use Illuminate\Foundation\Application;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use PHPUnit\Framework\TestCase;
use RuntimeException;

class HostedModeTest extends TestCase
{
    private const KEY = 'base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA';

    private string $base;
    private ?Container $previousContainer = null;

    protected function setUp(): void
    {
        $this->previousContainer = Container::getInstance();
        $this->base = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-hosted-'.bin2hex(random_bytes(6));
        mkdir($this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache', 0777, true);
    }

    protected function tearDown(): void
    {
        Container::setInstance($this->previousContainer);
        $cache = $this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php';
        if (file_exists($cache)) {
            unlink($cache);
        }
        @rmdir($this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache');
        @rmdir($this->base.DIRECTORY_SEPARATOR.'bootstrap');
        @rmdir($this->base);
    }

    private function makeApp(array $config): Application
    {
        $app = new Application($this->base);
        $app->instance('config', new Repository($config));
        Container::setInstance($app);

        return $app;
    }

    public function test_database_provider_uses_env_config_without_runtime_pipe(): void
    {
        $app = $this->makeApp([
            'app' => ['env' => 'production'],
            'runtime' => ['hosted_mode' => true, 'local_fallback' => false],
            'database' => ['default' => 'mysql'],
        ]);

        (new RuntimeDatabaseConfigServiceProvider($app))->register();

        $this->assertFalse($app->bound(RuntimeConfigClient::class));
        $this->assertSame('mysql', config('database.default'));
    }

    public function test_app_key_provider_accepts_valid_env_key_and_allows_config_cache(): void
    {
        file_put_contents(
            $this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php',
            "<?php return [];"
        );
        $app = $this->makeApp([
            'app' => ['env' => 'production', 'key' => self::KEY],
            'runtime' => ['hosted_mode' => true, 'local_fallback' => false],
        ]);

        (new RuntimeAppKeyServiceProvider($app))->register();

        $this->assertSame(self::KEY, config('app.key'));
    }

    public function test_app_key_provider_accepts_padded_key_generated_by_artisan(): void
    {
        // `php artisan key:generate` writes a 44-char padded base64 value.
        $padded = 'base64:'.base64_encode(str_repeat("\0", 32));
        $app = $this->makeApp([
            'app' => ['env' => 'production', 'key' => $padded],
            'runtime' => ['hosted_mode' => true, 'local_fallback' => false],
        ]);

        (new RuntimeAppKeyServiceProvider($app))->register();

        $this->assertSame($padded, config('app.key'));
    }

    public function test_app_key_provider_fails_closed_when_key_missing_or_invalid(): void
    {
        foreach (['', 'plain-key'] as $invalidKey) {
            $app = $this->makeApp([
                'app' => ['env' => 'production', 'key' => $invalidKey],
                'runtime' => ['hosted_mode' => true, 'local_fallback' => false],
            ]);

            try {
                (new RuntimeAppKeyServiceProvider($app))->register();
                $this->fail('Expected hosted mode to reject an invalid APP_KEY');
            } catch (RuntimeException $error) {
                $this->assertSame('app_key_missing_or_invalid', $error->getMessage());
            }
        }
    }

    public function test_activity_middleware_is_a_noop_in_hosted_mode(): void
    {
        $this->makeApp([
            'app' => ['env' => 'production'],
            'runtime' => ['hosted_mode' => true],
        ]);

        $middleware = new TrackRuntimeActivity();
        $request = Request::create('/jobs', 'GET');
        $response = $middleware->handle($request, static fn () => new Response('ok'));

        $this->assertSame(200, $response->getStatusCode());
        $this->assertSame('ok', $response->getContent());
    }
}
