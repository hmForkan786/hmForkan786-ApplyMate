<?php

namespace Tests\Feature\UpdateManager;

use App\Services\Update\LocalFixtureUpdateProvider;
use App\Services\Update\RemoteUpdateProvider;
use App\Services\Update\UpdateProviderFactory;
use App\Services\UpdateService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Tests\TestCase;

class P5UpdateProviderTest extends TestCase
{
    private string $root;
    private string $manifestPath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-p5-update-' . bin2hex(random_bytes(6));
        $this->app->useStoragePath($this->root . '/storage');
        File::ensureDirectoryExists($this->root . '/storage/app');
        $databasePath = $this->root . '/database.sqlite';
        touch($databasePath);
        $this->manifestPath = $this->root . '/update-manifest.json';

        config([
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => $databasePath,
            'app.version' => '1.0.0',
            'updates.provider' => 'local-fixture',
            'updates.local_manifest_path' => $this->manifestPath,
            'updates.manifest_path' => $this->manifestPath,
            'updates.release_source_url' => null,
            'updates.require_https' => true,
            'updates.install_root' => $this->root . '/managed',
            'updates.minimum_free_bytes' => 0,
            'updates.signature.required' => false,
        ]);
        DB::purge();
        $this->artisan('migrate:fresh', ['--force' => true])->run();
    }

    protected function tearDown(): void
    {
        DB::disconnect();
        DB::purge();
        File::deleteDirectory($this->root);
        parent::tearDown();
    }

    private function writeManifest(string $version): array
    {
        $package = $this->root . '/package.zip';
        File::put($package, 'fixture');
        $manifest = [
            'version' => $version,
            'sha256' => hash_file('sha256', $package),
            'size_bytes' => filesize($package),
            'platform' => 'windows',
            'package_path' => $package,
        ];
        File::put($this->manifestPath, json_encode($manifest));

        return $manifest;
    }

    public function test_local_provider_reads_configured_fixture(): void
    {
        $manifest = $this->writeManifest('2.0.0');
        $provider = new LocalFixtureUpdateProvider();
        $this->assertSame($manifest, $provider->fetchManifest());
        $this->assertFalse($provider->descriptor()['trusted_production_source']);
    }

    public function test_remote_provider_rejects_non_https_without_network_call(): void
    {
        config(['updates.release_source_url' => 'http://updates.invalid/manifest.json', 'updates.require_https' => true]);
        $this->assertNull((new RemoteUpdateProvider())->fetchManifest());
    }

    public function test_factory_rejects_unknown_provider(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        (new UpdateProviderFactory())->make('unknown');
    }

    public function test_update_service_uses_provider_manifest(): void
    {
        $this->writeManifest('2.0.0');
        $result = app(UpdateService::class)->checkForUpdates();
        $this->assertSame('update_available', $result['status']);
        $this->assertSame('2.0.0', $result['available']);
    }

    public function test_downgrade_is_rejected(): void
    {
        $this->writeManifest('0.9.0');
        $result = app(UpdateService::class)->checkForUpdates();
        $this->assertSame('up_to_date', $result['status']);
    }

    public function test_checksum_mismatch_is_rejected(): void
    {
        [$package] = [$this->root . '/package.zip'];
        File::put($package, 'fixture');
        $manifest = [
            'version' => '2.0.0',
            'sha256' => str_repeat('a', 64),
            'size_bytes' => filesize($package),
            'platform' => 'windows',
            'package_path' => $package,
        ];
        $verification = app(UpdateService::class)->verifyPackage($package, $manifest);
        $this->assertFalse($verification['verified']);
        $this->assertSame('checksum_mismatch', $verification['reason']);
    }
}
