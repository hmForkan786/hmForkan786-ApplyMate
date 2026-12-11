<?php

namespace Tests\Feature\BackupRestore;

use App\Services\BackupService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Tests\TestCase;

/**
 * Step 10: env-configured backup encryption passphrase fallback and
 * secondary destination copies. Encryption itself (chunked AES-256-GCM +
 * Argon2id) is covered by P5BackupRestoreTest; here we prove the new
 * config-driven paths end to end: create -> copy -> verify.
 */
class BackupEncryptionDestinationTest extends TestCase
{
    private string $root;

    private string $databasePath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-step10-' . bin2hex(random_bytes(6));
        $this->app->useStoragePath($this->root . '/storage');
        File::ensureDirectoryExists($this->root . '/storage/app/private');
        File::ensureDirectoryExists($this->root . '/storage/app/public');
        File::ensureDirectoryExists($this->root . '/backups');
        File::ensureDirectoryExists($this->root . '/backups-secondary');
        $this->databasePath = $this->root . '/database.sqlite';
        touch($this->databasePath);

        config([
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => $this->databasePath,
            'app.version' => '1.0.0',
            'backup.destination' => $this->root . '/backups',
            'backup.destination_paths' => [],
            'backup.audit_log' => $this->root . '/storage/logs/backup-audit.log',
            'backup.encryption.enabled' => false,
            'backup.encryption.passphrase' => null,
            'backup.retention.enabled' => false,
            'backup.schedule.enabled' => false,
            'backup.max_archive_bytes' => 2147483648,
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

    public function test_env_passphrase_enables_encryption_without_request_password(): void
    {
        config([
            'backup.encryption.enabled' => true,
            'backup.encryption.passphrase' => 'env-passphrase-123',
        ]);

        $service = app(BackupService::class);
        $result = $service->createBackup();

        $this->assertTrue($result['encrypted']);
        $this->assertStringEndsWith('.applymatebak', $result['archive_path']);
        $this->assertSame('encrypted', $result['record']->manifest['encryption']['status']);
        $this->assertFalse($service->verifyBackup($result['archive_path'])['verified']);
        $this->assertFalse($service->verifyBackup($result['archive_path'], 'wrong-passphrase')['verified']);
        $this->assertTrue($service->verifyBackup($result['archive_path'], 'env-passphrase-123')['verified']);
    }

    public function test_secondary_destination_receives_verified_copy(): void
    {
        $extraDir = $this->root . '/backups-secondary';
        config(['backup.destination_paths' => [$extraDir]]);

        $service = app(BackupService::class);
        $result = $service->createBackup();

        $this->assertCount(1, $result['copies']);
        $copy = $result['copies'][0];
        $this->assertSame($extraDir, dirname($copy));
        $this->assertFileExists($copy);
        $this->assertSame(
            hash_file('sha256', $result['archive_path']),
            hash_file('sha256', $copy),
        );
        $this->assertTrue($service->verifyBackup($copy)['verified']);
    }

    public function test_encrypted_copy_in_secondary_destination_verifies_with_passphrase(): void
    {
        config([
            'backup.encryption.enabled' => true,
            'backup.encryption.passphrase' => 'env-passphrase-123',
            'backup.destination_paths' => [$this->root . '/backups-secondary'],
        ]);

        $service = app(BackupService::class);
        $result = $service->createBackup();

        $this->assertCount(1, $result['copies']);
        $copy = $result['copies'][0];
        $this->assertStringEndsWith('.applymatebak', $copy);
        $this->assertFalse($service->verifyBackup($copy)['verified']);
        $this->assertTrue($service->verifyBackup($copy, 'env-passphrase-123')['verified']);
    }
}
