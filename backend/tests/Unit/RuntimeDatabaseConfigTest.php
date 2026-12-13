<?php

namespace Tests\Unit;

use App\Providers\RuntimeDatabaseConfigServiceProvider;
use App\Services\RuntimeConfigClient;
use Illuminate\Foundation\Application;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class FakeRuntimeConfigClient extends RuntimeConfigClient
{
    /** @param array<string, mixed> $data */
    public function __construct(private array $data, private ?string $error = null)
    {
    }

    /** @return array<string, mixed> */
    public function fetch(): array
    {
        if ($this->error !== null) {
            throw new RuntimeException($this->error);
        }

        return $this->data;
    }
}

class RuntimeDatabaseConfigTest extends TestCase
{
    private const PASSWORD = 'protected-db-password-not-for-display';

    private string $base;
    private Application $app;

    protected function setUp(): void
    {
        $this->base = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-dbconfig-'.bin2hex(random_bytes(6));
        mkdir($this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache', 0777, true);
        $this->app = new Application($this->base);
        $this->app->instance('config', new \Illuminate\Config\Repository([
            'app' => ['env' => 'testing'],
            'runtime' => ['local_fallback' => false],
        ]));
    }

    protected function tearDown(): void
    {
        $cache = $this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php';
        if (file_exists($cache)) {
            unlink($cache);
        }
        @rmdir($this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache');
        @rmdir($this->base.DIRECTORY_SEPARATOR.'bootstrap');
        @rmdir($this->base);
    }

    /** @return array<string, mixed> */
    private function configData(): array
    {
        return [
            'connection' => 'mysql',
            'host' => '127.0.0.1',
            'port' => 3308,
            'database' => 'applymate',
            'username' => 'applymate_app',
            'password' => self::PASSWORD,
            'charset' => 'utf8mb4',
            'collation' => 'utf8mb4_unicode_ci',
        ];
    }

    public function test_provider_populates_mysql_connection_from_protected_channel(): void
    {
        $this->app->instance(RuntimeConfigClient::class, new FakeRuntimeConfigClient($this->configData()));
        (new RuntimeDatabaseConfigServiceProvider($this->app))->register();

        $this->assertSame('mysql', config('database.default'));
        $this->assertSame('127.0.0.1', config('database.connections.mysql.host'));
        $this->assertSame(3308, config('database.connections.mysql.port'));
        $this->assertSame('applymate', config('database.connections.mysql.database'));
        $this->assertSame('applymate_app', config('database.connections.mysql.username'));
        $this->assertSame(self::PASSWORD, config('database.connections.mysql.password'));
        $this->assertSame('utf8mb4', config('database.connections.mysql.charset'));
    }

    public function test_protected_delivery_failure_fails_closed(): void
    {
        $this->app->instance(RuntimeConfigClient::class, new FakeRuntimeConfigClient([], 'RUNTIME_CONFIG_UNAVAILABLE'));

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('runtime_database_config_unavailable');
        (new RuntimeDatabaseConfigServiceProvider($this->app))->register();
    }

    public function test_local_fallback_does_not_override_disabled_flag(): void
    {
        config(['app.env' => 'local', 'runtime.local_fallback' => false]);
        $this->app->instance(RuntimeConfigClient::class, new FakeRuntimeConfigClient([], 'RUNTIME_CONFIG_UNAVAILABLE'));

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('runtime_database_config_unavailable');
        (new RuntimeDatabaseConfigServiceProvider($this->app))->register();
    }

    public function test_config_cache_fails_closed_before_protected_fetch(): void
    {
        file_put_contents(
            $this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php',
            "<?php return [];"
        );
        $client = new FakeRuntimeConfigClient($this->configData());
        $this->app->instance(RuntimeConfigClient::class, $client);

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('app_config_cache_present');
        (new RuntimeDatabaseConfigServiceProvider($this->app))->register();
    }

    /** @return resource */
    private function memoryStream(string $bytes)
    {
        $stream = fopen('php://temp', 'r+b');
        fwrite($stream, $bytes);
        rewind($stream);

        return $stream;
    }

    public function test_malformed_pipe_response_fails_closed(): void
    {
        $client = new RuntimeConfigClient();
        $readFrame = new \ReflectionMethod($client, 'readFrame');
        $readFrame->setAccessible(true);

        try {
            $readFrame->invoke($client, $this->memoryStream(pack('V', 8).'short'));
            $this->fail('Expected a fixed-format failure');
        } catch (RuntimeException $error) {
            $this->assertSame('RUNTIME_CONFIG_INVALID', $error->getMessage());
        }
    }

    public function test_incomplete_pipe_response_fails_closed(): void
    {
        $client = new RuntimeConfigClient();
        $readFrame = new \ReflectionMethod($client, 'readFrame');
        $readFrame->setAccessible(true);

        try {
            $readFrame->invoke($client, $this->memoryStream(pack('V', 128).'partial'));
            $this->fail('Expected a fixed-format failure');
        } catch (RuntimeException $error) {
            $this->assertSame('RUNTIME_CONFIG_UNAVAILABLE', $error->getMessage());
        }
    }

    public function test_runtime_providers_initialize_in_two_simultaneous_processes(): void
    {
        $fixture = dirname(__DIR__, 2).DIRECTORY_SEPARATOR.'tests'
            .DIRECTORY_SEPARATOR.'Fixtures'.DIRECTORY_SEPARATOR.'RuntimeConcurrentBootstrap.php';
        $this->assertFileExists($fixture);
        $command = escapeshellarg(PHP_BINARY).' '.escapeshellarg($fixture);
        $descriptors = [
            0 => ['pipe', 'r'],
            1 => ['pipe', 'w'],
            2 => ['pipe', 'w'],
        ];

        $processes = [];
        for ($index = 0; $index < 2; $index++) {
            $pipes = [];
            $process = proc_open($command, $descriptors, $pipes);
            $this->assertIsResource($process, 'concurrent bootstrap process must start');
            fclose($pipes[0]);
            $processes[] = [$process, $pipes];
        }

        foreach ($processes as [$process, $pipes]) {
            $stdout = stream_get_contents($pipes[1]);
            $stderr = stream_get_contents($pipes[2]);
            fclose($pipes[1]);
            fclose($pipes[2]);
            $exit = proc_close($process);

            $this->assertSame(0, $exit, 'bootstrap must succeed: '.$stderr);
            $this->assertStringContainsString('runtime_config=ok', $stdout);
            $this->assertStringContainsString('app_key=ok', $stdout);
            $this->assertStringContainsString('port=3308', $stdout);
        }
    }

    public function test_diagnostics_never_contain_the_database_password(): void
    {
        $this->app->instance(RuntimeConfigClient::class, new FakeRuntimeConfigClient([], 'RUNTIME_CONFIG_UNAVAILABLE'));
        try {
            (new RuntimeDatabaseConfigServiceProvider($this->app))->register();
            $this->fail('Expected fail-closed exception');
        } catch (RuntimeException $error) {
            $this->assertStringNotContainsString(self::PASSWORD, $error->getMessage());
            $this->assertStringNotContainsString('applymate_app', $error->getMessage());
        }
    }

    public function test_empty_worker_pair_is_treated_as_absent(): void
    {
        $client = new RuntimeConfigClient();
        $validate = new \ReflectionMethod($client, 'validate');
        $validate->setAccessible(true);

        /** @var array<string, mixed> $validated */
        $validated = $validate->invoke($client, $this->configData() + [
            'worker_url' => '',
            'worker_token' => '',
        ]);

        $this->assertNull($validated['worker_url']);
        $this->assertNull($validated['worker_token']);
    }

    public function test_partial_worker_pair_is_treated_as_absent(): void
    {
        $client = new RuntimeConfigClient();
        $validate = new \ReflectionMethod($client, 'validate');
        $validate->setAccessible(true);

        /** @var array<string, mixed> $validated */
        $validated = $validate->invoke($client, $this->configData() + [
            'worker_url' => 'http://127.0.0.1:8100',
            'worker_token' => '',
        ]);

        $this->assertNull($validated['worker_url']);
        $this->assertNull($validated['worker_token']);
    }

    public function test_read_exact_fails_closed_on_stalled_pipe(): void
    {
        $client = new RuntimeConfigClient();
        $readExact = new \ReflectionMethod($client, 'readExact');
        $readExact->setAccessible(true);

        // A live but silent pipe returns an empty string without EOF or a
        // stream timeout flag. The client must stop after its bounded deadline
        // instead of spinning until max_execution_time kills the request.
        $pair = @stream_socket_pair(STREAM_PF_INET, STREAM_SOCK_STREAM, 0);
        if ($pair === false) {
            $this->markTestSkipped('Socket pair unavailable on this platform');
        }
        stream_set_timeout($pair[0], 0, 200_000);
        $started = microtime(true);
        try {
            $readExact->invoke($client, $pair[0], 12);
            $this->fail('Expected a bounded pipe failure');
        } catch (RuntimeException $error) {
            // Both codes are fixed, log-safe fail-closed outcomes. The
            // regression being guarded against is an unbounded fread spin.
            $this->assertContains($error->getMessage(), [
                'RUNTIME_CONFIG_TIMEOUT',
                'RUNTIME_CONFIG_UNAVAILABLE',
            ]);
            $this->assertLessThan(8.0, microtime(true) - $started);
        } finally {
            fclose($pair[0]);
            fclose($pair[1]);
        }
    }

    public function test_invalid_non_empty_worker_pair_still_fails_closed(): void
    {
        $client = new RuntimeConfigClient();
        $validate = new \ReflectionMethod($client, 'validate');
        $validate->setAccessible(true);

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('RUNTIME_CONFIG_INVALID');
        $validate->invoke($client, $this->configData() + [
            'worker_url' => 'http://10.0.0.5:8100',
            'worker_token' => 'not-empty',
        ]);
    }
}
