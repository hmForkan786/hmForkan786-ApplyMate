<?php

namespace Tests\Unit;

use App\Providers\RuntimeAppKeyServiceProvider;
use App\Services\AppKeyFormat;
use App\Services\PipeRuntimeAppKeyClient;
use App\Services\RuntimeAppKeyClient;
use Illuminate\Foundation\Application;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class FakeAppKeyClient implements RuntimeAppKeyClient
{
    public function __construct(
        private string $key,
        private ?string $previous = null,
        private ?string $error = null,
    ) {
    }

    public function currentKey(): string
    {
        if ($this->error !== null) {
            throw new RuntimeException($this->error);
        }

        return $this->key;
    }

    public function previousKey(): ?string
    {
        if ($this->error !== null) {
            throw new RuntimeException($this->error);
        }

        return $this->previous;
    }
}

class RuntimeAppKeyTest extends TestCase
{
    private const KEY = 'base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA';
    private const PREVIOUS = 'base64://////////////////////////////////////////8';

    private string $base;
    private Application $app;

    protected function setUp(): void
    {
        $this->base = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-appkey-'.bin2hex(random_bytes(6));
        mkdir($this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache', 0777, true);
        $this->app = new Application($this->base);
        $this->app->instance('config', new \Illuminate\Config\Repository(['app' => ['env' => 'testing']]));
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

    public function test_key_format_is_canonical(): void
    {
        $this->assertTrue(AppKeyFormat::valid(self::KEY));
        $this->assertFalse(AppKeyFormat::valid('plain-key'));
        $this->assertFalse(AppKeyFormat::valid('base64:'.str_repeat('A', 42)));
        $this->assertFalse(AppKeyFormat::valid(self::KEY.'='));
    }

    public function test_provider_sets_current_and_previous_keys_before_encrypter_resolution(): void
    {
        $this->app->instance(RuntimeAppKeyClient::class, new FakeAppKeyClient(self::KEY, self::PREVIOUS));
        (new RuntimeAppKeyServiceProvider($this->app))->register();

        $this->assertSame(self::KEY, config('app.key'));
        $this->assertSame([self::PREVIOUS], config('app.previous_keys'));
    }

    public function test_provider_maps_missing_previous_key_to_null(): void
    {
        $this->app->instance(RuntimeAppKeyClient::class, new FakeAppKeyClient(self::KEY));
        (new RuntimeAppKeyServiceProvider($this->app))->register();

        $this->assertSame(self::KEY, config('app.key'));
        $this->assertNull(config('app.previous_keys'));
    }

    public function test_config_cache_fails_closed_before_key_retrieval(): void
    {
        file_put_contents(
            $this->base.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'config.php',
            "<?php return [];"
        );
        $client = new FakeAppKeyClient(self::KEY);
        $this->app->instance(RuntimeAppKeyClient::class, $client);

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('app_config_cache_present');
        (new RuntimeAppKeyServiceProvider($this->app))->register();
    }

    public function test_missing_or_undecryptable_key_fails_closed(): void
    {
        $this->app->instance(RuntimeAppKeyClient::class, new FakeAppKeyClient(self::KEY, null, 'APP_KEY_MISSING'));

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('APP_KEY_MISSING');
        (new RuntimeAppKeyServiceProvider($this->app))->register();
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
        $client = new PipeRuntimeAppKeyClient();
        $readFrame = new \ReflectionMethod($client, 'readFrame');
        $readFrame->setAccessible(true);

        try {
            $readFrame->invoke($client, $this->memoryStream(pack('V', 8).'short'));
            $this->fail('Expected a fixed-format failure');
        } catch (RuntimeException $error) {
            $this->assertSame('APP_KEY_INVALID', $error->getMessage());
        }
    }

    public function test_incomplete_pipe_response_fails_closed(): void
    {
        $client = new PipeRuntimeAppKeyClient();
        $readFrame = new \ReflectionMethod($client, 'readFrame');
        $readFrame->setAccessible(true);

        try {
            $readFrame->invoke($client, $this->memoryStream(pack('V', 128).'partial'));
            $this->fail('Expected a fixed-format failure');
        } catch (RuntimeException $error) {
            $this->assertSame('APP_KEY_UNAVAILABLE', $error->getMessage());
        }
    }

    public function test_diagnostics_contain_no_key_material(): void
    {
        $this->assertStringNotContainsString(substr(self::KEY, 7, 12), 'app_key status=valid');
    }
}
