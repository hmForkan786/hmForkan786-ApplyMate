<?php

namespace Tests\Feature\UpdateManager;

use App\Services\Update\LocalFixtureUpdateProvider;
use App\Services\Update\RemoteUpdateProvider;
use App\Services\UpdateService;
use App\Services\UpdateTrustService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Tests\TestCase;
use ZipArchive;

/** Isolated Ed25519 update and rollback qualification in P5-1-Isolated. */
class P51UpdateAcceptanceTest extends TestCase
{
    private string $root;
    private string $secretKey;
    private string $publicKeyPath;
    private string $manifestPath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->root = (string) getenv('APPLYMATE_P51_ROOT');
        if ($this->root === '' || ! is_dir($this->root)) {
            $this->markTestSkipped('Authorized isolated P5-1 environment is not configured.');
        }
        $this->root .= '/update-acceptance';
        $this->app->useStoragePath($this->root . '/storage');
        File::ensureDirectoryExists($this->root . '/storage/app/private/resumes');
        File::ensureDirectoryExists($this->root . '/baseline');
        File::put($this->root . '/baseline/app.txt', 'baseline-app');

        $keypair = sodium_crypto_sign_keypair();
        $this->publicKeyPath = $this->root . '/trust/public.key';
        File::ensureDirectoryExists(dirname($this->publicKeyPath));
        File::put($this->publicKeyPath, sodium_crypto_sign_publickey($keypair));
        $this->secretKey = sodium_crypto_sign_secretkey($keypair);
        $this->manifestPath = $this->root . '/update-manifest.json';

        $databasePath = $this->root . '/database.sqlite';
        touch($databasePath);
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
            'updates.staging_root' => $this->root . '/staging',
            'updates.recovery_root' => $this->root . '/recovery',
            'updates.baseline_source' => $this->root . '/baseline',
            'updates.minimum_free_bytes' => 0,
            'updates.require_recovery_point' => true,
            'updates.allow_migrations' => false,
            'updates.allow_local_package_source' => false,
            'updates.signature.required' => true,
            'updates.signature.public_key_path' => $this->publicKeyPath,
            'updates.signature.key_id' => 'p51-key',
        ]);
        DB::purge();
        $this->artisan('migrate:fresh', ['--force' => true])->run();
    }

    /** @return array{0:string,1:array} */
    private function makePackage(string $version, string $content): array
    {
        $package = $this->root . '/package-' . $version . '.zip';
        $zip = new ZipArchive();
        $zip->open($package, ZipArchive::CREATE | ZipArchive::OVERWRITE);
        $zip->addFromString('app.txt', $content);
        $zip->addFromString('version.json', json_encode(['version' => $version]));
        $zip->close();

        return [$package, [
            'version' => $version,
            'sha256' => hash_file('sha256', $package),
            'size_bytes' => filesize($package),
            'platform' => 'windows',
            'entrypoint' => 'app.txt',
            'package_path' => $package,
        ]];
    }

    private function sign(array $manifest): array
    {
        $payload = app(UpdateTrustService::class)->canonicalPayload($manifest);
        $manifest['signature'] = base64_encode(sodium_crypto_sign_detached($payload, $this->secretKey));
        $manifest['signature_algorithm'] = 'ed25519';
        $manifest['key_id'] = 'p51-key';

        return $manifest;
    }

    public function test_trusted_signed_update_is_discovered_downloaded_installed_and_rolled_back(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'p51-new-app');
        $signed = $this->sign($manifest);
        File::put($this->manifestPath, json_encode($signed));

        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'p51-user-cv');

        $this->assertFileExists($package);
        $this->assertArrayHasKey('package_path', $signed);
        $this->assertFileExists((string) $signed['package_path']);

        $check = app(UpdateService::class)->checkForUpdates();
        $this->assertSame('update_available', $check['status']);
        $this->assertSame('1.1.0', $check['available']);

        $service = app(UpdateService::class);
        $download = $service->downloadUpdate($signed, $this->root . '/downloads');
        $this->assertFileExists($download);

        $install = $service->installUpdate($download, $signed);
        $this->assertSame('completed', $install['status']);
        $this->assertSame('1.1.0', $service->currentVersion());
        $this->assertNotNull($install['recovery_path']);
        $this->assertSame('p51-user-cv', File::get($this->root . '/storage/app/private/resumes/cv.txt'));

        // Simulated post-update health failure followed by controlled rollback.
        $service->transition('FAILED', ['error_message' => 'simulated health failure']);
        $rollback = $service->rollback('p51-health-failure');
        $this->assertSame('rolled_back', $rollback['status']);
        $this->assertSame('1.0.0', $service->currentVersion());
        $this->assertSame('p51-user-cv', File::get($this->root . '/storage/app/private/resumes/cv.txt'));
        $this->assertTrue($service->status()['rollback_available']);
    }

    public function test_unsigned_tampered_untrusted_and_downgrade_updates_are_rejected(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'p51-new-app');

        $unsigned = app(UpdateService::class)->verifyPackage($package, $manifest);
        $this->assertFalse($unsigned['verified']);
        $this->assertSame('signature_missing', $unsigned['reason']);

        $signed = $this->sign($manifest);
        $signed['version'] = '0.9.0';
        $this->assertSame('up_to_date', app(UpdateService::class)->checkForUpdates($this->writeSignedManifest($this->resign($signed)))['status']);

        $tampered = $this->sign($manifest);
        $tampered['sha256'] = str_repeat('a', 64);
        $this->assertFalse(app(UpdateService::class)->verifyPackage($package, $tampered)['verified']);

        $untrusted = $this->sign($manifest);
        $untrusted['key_id'] = 'other-key';
        $this->assertFalse(app(UpdateService::class)->verifyPackage($package, $untrusted)['verified']);
    }

    private function resign(array $manifest): array
    {
        $payload = app(UpdateTrustService::class)->canonicalPayload($manifest);
        $manifest['signature'] = base64_encode(sodium_crypto_sign_detached($payload, $this->secretKey));

        return $manifest;
    }

    private function writeSignedManifest(array $manifest): string
    {
        File::put($this->manifestPath, json_encode($manifest));

        return $this->manifestPath;
    }

    public function test_provider_and_production_release_config_are_ready(): void
    {
        $this->assertInstanceOf(LocalFixtureUpdateProvider::class, new LocalFixtureUpdateProvider());
        $this->assertFalse((new RemoteUpdateProvider())->descriptor()['trusted_production_source']);
        $this->assertTrue((bool) config('updates.require_https'));
        $this->assertArrayHasKey('manifest_url', config('updates'));
        $this->assertArrayHasKey('channel', config('updates'));
        $this->assertArrayHasKey('trusted_public_keys', config('updates'));
    }
}
