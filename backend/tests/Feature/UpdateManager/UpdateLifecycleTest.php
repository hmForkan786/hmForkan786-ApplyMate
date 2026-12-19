<?php

namespace Tests\Feature\UpdateManager;

use App\Models\User;
use App\Services\UpdateService;
use App\Services\UpdateTrustService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;
use ZipArchive;

class UpdateLifecycleTest extends TestCase
{
    private string $root;

    private string $databasePath;

    private string $publicKeyPath;

    private string $secretKey;

    protected function setUp(): void
    {
        parent::setUp();

        $this->root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-update-' . bin2hex(random_bytes(6));
        $this->app->useStoragePath($this->root . DIRECTORY_SEPARATOR . 'storage');
        File::ensureDirectoryExists($this->root . '/storage/app');

        $this->databasePath = $this->root . DIRECTORY_SEPARATOR . 'database.sqlite';
        touch($this->databasePath);

        $keypair = sodium_crypto_sign_keypair();
        $this->publicKeyPath = $this->root . DIRECTORY_SEPARATOR . 'trust' . DIRECTORY_SEPARATOR . 'public.key';
        File::ensureDirectoryExists(dirname($this->publicKeyPath));
        File::put($this->publicKeyPath, sodium_crypto_sign_publickey($keypair));
        $this->secretKey = sodium_crypto_sign_secretkey($keypair);

        File::ensureDirectoryExists($this->root . '/baseline');
        File::put($this->root . '/baseline/app.txt', 'baseline-app');

        config([
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => $this->databasePath,
            'app.version' => '1.0.0',
            'updates.install_root' => $this->root . '/managed',
            'updates.staging_root' => $this->root . '/staging',
            'updates.recovery_root' => $this->root . '/recovery',
            'updates.baseline_source' => $this->root . '/baseline',
            'updates.minimum_free_bytes' => 0,
            'updates.require_recovery_point' => true,
            'updates.allow_migrations' => false,
            'updates.allow_local_package_source' => false,
            'updates.signature.required' => false,
            'updates.signature.public_key_path' => $this->publicKeyPath,
            'updates.signature.key_id' => 'test-key',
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

    /**
     * @return array{0: string, 1: array}
     */
    private function makePackage(string $version, string $content, array $extra = []): array
    {
        $package = $this->root . '/package-' . $version . '-' . bin2hex(random_bytes(4)) . '.zip';
        $zip = new ZipArchive();
        $this->assertTrue($zip->open($package, ZipArchive::CREATE | ZipArchive::OVERWRITE) === true);
        $zip->addFromString('app.txt', $content);
        $zip->addFromString('version.json', json_encode(['version' => $version]));
        $zip->close();

        $manifest = array_merge([
            'version' => $version,
            'sha256' => hash_file('sha256', $package),
            'size_bytes' => filesize($package),
            'platform' => 'windows',
            'entrypoint' => 'app.txt',
        ], $extra);

        return [$package, $manifest];
    }

    private function sign(array $manifest): array
    {
        $payload = app(UpdateTrustService::class)->canonicalPayload($manifest);
        $manifest['signature'] = base64_encode(sodium_crypto_sign_detached($payload, $this->secretKey));
        $manifest['signature_algorithm'] = 'ed25519';
        $manifest['key_id'] = 'test-key';

        return $manifest;
    }

    public function test_valid_signed_package_is_accepted(): void
    {
        config(['updates.signature.required' => true]);

        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest = $this->sign($manifest);

        $result = app(UpdateService::class)->verifyPackage($package, $manifest);

        $this->assertTrue($result['verified']);
        $this->assertSame('signature_verified', $result['signature']);
    }

    public function test_invalid_signature_is_rejected(): void
    {
        config(['updates.signature.required' => true]);

        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest = $this->sign($manifest);
        $manifest['signature'] = base64_encode(str_repeat("\0", 64));

        $result = app(UpdateService::class)->verifyPackage($package, $manifest);

        $this->assertFalse($result['verified']);
        $this->assertSame('signature_invalid', $result['reason']);
    }

    public function test_missing_trust_configuration_is_rejected_when_required(): void
    {
        config([
            'updates.signature.required' => true,
            'updates.signature.public_key_path' => null,
        ]);

        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest['signature'] = base64_encode(str_repeat("\0", 64));
        $manifest['signature_algorithm'] = 'ed25519';

        $result = app(UpdateService::class)->verifyPackage($package, $manifest);

        $this->assertFalse($result['verified']);
        $this->assertSame('trust_not_configured', $result['reason']);
    }

    public function test_checksum_platform_and_size_failures_are_rejected(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');

        $badChecksum = $manifest;
        $badChecksum['sha256'] = str_repeat('a', 64);
        $this->assertSame('checksum_mismatch', app(UpdateService::class)->verifyPackage($package, $badChecksum)['reason']);

        $badPlatform = $manifest;
        $badPlatform['platform'] = 'linux';
        $this->assertSame('unsupported_platform', app(UpdateService::class)->verifyPackage($package, $badPlatform)['reason']);

        $badSize = $manifest;
        $badSize['size_bytes'] = filesize($package) + 10;
        $this->assertSame('size_mismatch', app(UpdateService::class)->verifyPackage($package, $badSize)['reason']);
    }

    public function test_unsigned_manifest_is_rejected_when_trust_key_is_configured(): void
    {
        // setUp provisions a verification key while signature.required is
        // false: trust material alone must enforce signatures.
        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');

        $result = app(UpdateService::class)->verifyPackage($package, $manifest);

        $this->assertFalse($result['verified']);
        $this->assertSame('signature_missing', $result['reason']);
    }

    public function test_archive_expansion_limit_is_enforced(): void
    {
        config(['updates.max_uncompressed_bytes' => 64]);

        [$package, $manifest] = $this->makePackage('1.1.0', str_repeat('a', 4096));

        $result = app(UpdateService::class)->verifyPackage($package, $manifest);

        $this->assertFalse($result['verified']);
        $this->assertSame('unsafe_archive', $result['reason']);
    }

    public function test_insecure_http_release_source_is_rejected(): void
    {
        $manifest = $this->sign([
            'version' => '1.1.0',
            'sha256' => str_repeat('a', 64),
            'size_bytes' => 10,
            'platform' => 'windows',
            'package_url' => 'http://example.com/update.zip',
        ]);

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('HTTPS is required');

        app(UpdateService::class)->downloadUpdate($manifest, $this->root . '/downloads');
    }

    public function test_install_activates_new_version_and_rollback_restores_previous_pointer(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest = $this->sign($manifest);

        $service = app(UpdateService::class);
        $result = $service->installUpdate($package, $manifest);

        $this->assertSame('completed', $result['status']);
        $this->assertSame('1.1.0', $service->currentVersion());
        $this->assertSame('new-app', File::get($this->root . '/managed/versions/1.1.0/app.txt'));
        $this->assertSame('baseline-app', File::get($this->root . '/managed/versions/1.0.0/app.txt'));
        $this->assertFileExists((string) $result['recovery_path']);
        $this->assertTrue($service->status()['rollback_available']);

        $rollback = $service->rollback('acceptance-failure');

        $this->assertSame('rolled_back', $rollback['status']);
        $this->assertSame('1.0.0', $service->currentVersion());
        $this->assertFalse($rollback['database_restored']);
        $this->assertSame('baseline-app', File::get($this->root . '/managed/versions/1.0.0/app.txt'));
        $this->assertSame('ROLLED_BACK', $service->status()['state']);
    }

    public function test_preflight_blocks_declared_migration_when_policy_disallows_it(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app', ['requires_migration' => true]);
        $manifest = $this->sign($manifest);

        $service = app(UpdateService::class);
        $preflight = $service->preflight($manifest, $package);

        $this->assertFalse($preflight['ok']);
        $this->assertFalse($preflight['checks']['migration_policy']['ok']);

        $result = $service->installUpdate($package, $manifest);
        $this->assertSame('failed', $result['status']);
        $this->assertSame('preflight_failed', $result['reason']);
        $this->assertSame('1.0.0', $service->currentVersion());
    }

    public function test_rollback_requires_recovery_point_when_schema_changed(): void
    {
        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest = $this->sign($manifest);

        $service = app(UpdateService::class);
        $this->assertSame('completed', $service->installUpdate($package, $manifest)['status']);

        $service->transition('FAILED', [
            'error_message' => 'simulated schema migration',
            'metadata' => [
                'previous_version' => '1.0.0',
                'schema_before' => '10:5:m1',
                'schema_after' => '12:6:m3',
                'recovery_path' => null,
            ],
        ]);

        $rollback = $service->rollback('schema-change');

        $this->assertSame('recovery_required', $rollback['status']);
        $this->assertSame('database_downgrade_requires_recovery_point', $rollback['reason']);
        $this->assertSame('1.1.0', $service->currentVersion());
        $this->assertSame('RECOVERY_REQUIRED', $service->status()['state']);
    }

    public function test_rollback_restores_verified_database_recovery_point(): void
    {
        $user = User::factory()->create(['email' => 'recovery@example.test']);

        [$package, $manifest] = $this->makePackage('1.1.0', 'new-app');
        $manifest = $this->sign($manifest);

        $service = app(UpdateService::class);
        $install = $service->installUpdate($package, $manifest);
        $this->assertSame('completed', $install['status']);
        $recoveryPath = (string) $install['recovery_path'];
        $this->assertFileExists($recoveryPath);

        // Simulate a destructive post-update schema change and data loss.
        $user->delete();
        $this->assertDatabaseMissing('users', ['email' => 'recovery@example.test']);

        $service->transition('FAILED', [
            'error_message' => 'simulated destructive migration',
            'metadata' => [
                'previous_version' => '1.0.0',
                'schema_before' => '10:5:m1',
                'schema_after' => '12:6:m3',
                'recovery_path' => $recoveryPath,
            ],
        ]);

        $rollback = $service->rollback('database-recovery');

        $this->assertSame('rolled_back', $rollback['status']);
        $this->assertTrue($rollback['database_restored']);
        $this->assertSame('1.0.0', $service->currentVersion());
        $this->assertDatabaseHas('users', ['email' => 'recovery@example.test']);
    }

    public function test_interrupted_update_is_marked_recovery_required(): void
    {
        $service = app(UpdateService::class);
        $service->transition('INSTALLING', ['to_version' => '1.1.0']);

        $recovery = $service->recoverInterrupted();

        $this->assertSame('recovery_required', $recovery['status']);
        $this->assertSame('INSTALLING', $recovery['previous_state']);
        $this->assertSame('RECOVERY_REQUIRED', $service->status()['state']);
    }

    public function test_update_status_and_rollback_endpoints_enforce_admin_and_confirmation(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => false]));
        $this->getJson('/api/v1/updates/status')->assertStatus(403);

        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));
        $this->getJson('/api/v1/updates/status')->assertOk()->assertJsonStructure(['state', 'current_version', 'rollback_available']);

        $this->postJson('/api/v1/updates/rollback', ['reason' => 'test'])
            ->assertStatus(422)
            ->assertJsonValidationErrors('confirm');
    }
}
