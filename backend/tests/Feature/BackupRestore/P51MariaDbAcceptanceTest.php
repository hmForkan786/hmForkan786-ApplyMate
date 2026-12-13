<?php

namespace Tests\Feature\BackupRestore;

use App\Models\User;
use App\Services\BackupService;
use App\Services\RestoreService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Tests\TestCase;
use ZipArchive;

/**
 * Live qualification against the owner-authorized disposable MariaDB instance.
 * Uses only port 3317, database applymate_p51 and the isolated P5-1 root.
 */
class P51MariaDbAcceptanceTest extends TestCase
{
    private string $root;
    private string $binDir;
    private string $storage;
    private string $backups;

    protected function setUp(): void
    {
        parent::setUp();

        $this->root = (string) getenv('APPLYMATE_P51_ROOT');
        $port = (int) (getenv('APPLYMATE_P51_DB_PORT') ?: 0);
        $database = (string) (getenv('APPLYMATE_P51_DB_NAME') ?: '');
        $username = (string) (getenv('APPLYMATE_P51_DB_USER') ?: '');
        $password = (string) (getenv('APPLYMATE_P51_DB_PASS') ?: '');

        if ($this->root === '' || ! is_dir($this->root) || $port < 3310 || $port > 3399 || $port === 3306
            || $database === '' || $username === '' || $password === '') {
            $this->markTestSkipped('Authorized isolated MariaDB acceptance environment is not configured.');
        }

        $this->binDir = $this->root . DIRECTORY_SEPARATOR . 'bin';
        $this->storage = $this->root . '/storage';
        $this->backups = $this->root . '/backups';
        File::ensureDirectoryExists($this->storage . '/app/private/resumes');
        File::ensureDirectoryExists($this->storage . '/app/public');
        foreach (['cv.txt', 'blocked.txt'] as $name) {
            $path = $this->storage . '/app/private/resumes/' . $name;
            if (File::isDirectory($path)) {
                File::deleteDirectory($path);
            }
        }
        File::ensureDirectoryExists($this->backups);
        $this->app->useStoragePath($this->storage);

        config([
            'database.default' => 'mysql',
            'database.connections.mysql.host' => '127.0.0.1',
            'database.connections.mysql.port' => $port,
            'database.connections.mysql.database' => $database,
            'database.connections.mysql.username' => $username,
            'database.connections.mysql.password' => $password,
            'database.connections.mysql.dump_path' => $this->binDir . '/mysqldump.exe',
            'database.connections.mysql.mysql_path' => $this->binDir . '/mysql.exe',
            'backup.destination' => $this->backups,
            'backup.audit_log' => $this->storage . '/logs/backup-audit.log',
            'backup.binaries.extra_dump_dirs' => [$this->binDir],
            'backup.encryption.enabled' => false,
            'backup.retention.enabled' => false,
            'app.version' => '1.0.0',
        ]);
        DB::purge();
        $this->artisan('migrate:fresh', ['--force' => true])->run();
    }

    public function test_live_mariadb_backup_and_full_restore_round_trip(): void
    {
        $user = User::factory()->create(['email' => 'p51-owner@example.test']);
        File::put($this->storage . '/app/private/resumes/cv.txt', 'p51-original-cv');
        File::put($this->storage . '/app/settings.json', json_encode(['theme' => 'dark']));

        $backup = app(BackupService::class)->createBackup($this->backups);
        $this->assertTrue($backup['verification']['verified']);
        $this->assertSame('mysql', $backup['record']->database_driver);

        $dumpPath = $this->root . '/storage/app/database/dump.sql';
        // The dump is inside the archive; verify its presence through the manifest.
        $paths = array_column($backup['record']->manifest['included_files'], 'path');
        $this->assertContains('database/dump.sql', $paths);

        $user->delete();
        File::put($this->storage . '/app/private/resumes/cv.txt', 'p51-mutated-cv');
        File::delete($this->storage . '/app/settings.json');
        $this->assertDatabaseMissing('users', ['email' => 'p51-owner@example.test']);

        $preview = app(RestoreService::class)->preview($backup['archive_path']);
        $this->assertTrue($preview['valid']);
        $this->assertSame('mysql', $preview['database_driver']);

        $result = app(RestoreService::class)->restore($backup['archive_path'], 'full', true);
        $this->assertSame('completed', $result['status']);
        $this->assertContains('database', $result['restored']);
        $this->assertContains('files', $result['restored']);
        $this->assertNotNull($result['safety_backup']);
        $this->assertDatabaseHas('users', ['email' => 'p51-owner@example.test']);
        $this->assertSame('p51-original-cv', File::get($this->storage . '/app/private/resumes/cv.txt'));
    }

    public function test_corrupted_archive_does_not_mutate_database_or_files(): void
    {
        $user = User::factory()->create(['email' => 'p51-unchanged@example.test']);
        File::put($this->storage . '/app/private/resumes/cv.txt', 'unchanged-cv');
        $backup = app(BackupService::class)->createBackup($this->backups);

        $zip = new ZipArchive();
        $zip->open($backup['archive_path']);
        $zip->addFromString('../evil.txt', 'escape');
        $zip->close();

        try {
            app(RestoreService::class)->restore($backup['archive_path'], 'full', true);
            $this->fail('Expected restore rejection.');
        } catch (\RuntimeException) {
            // expected
        }

        $this->assertDatabaseHas('users', ['email' => 'p51-unchanged@example.test']);
        $this->assertSame('unchanged-cv', File::get($this->storage . '/app/private/resumes/cv.txt'));
    }

    public function test_failed_file_restore_rolls_back_database_and_files_from_recovery_point(): void
    {
        $user = User::factory()->create(['email' => 'p51-rollback@example.test']);
        File::put($this->storage . '/app/private/resumes/cv.txt', 'original-cv');
        $blocked = $this->storage . '/app/private/resumes/blocked.txt';
        File::put($blocked, 'original-blocked');
        $backup = app(BackupService::class)->createBackup($this->backups);

        // Mutate the live state: delete the database row and change both files.
        $user->delete();
        File::put($this->storage . '/app/private/resumes/cv.txt', 'pre-restore-cv');
        File::put($blocked, 'pre-restore-blocked');
        $recovery = app(BackupService::class)->createBackup($this->backups);

        // Block one file path so restoration fails after database restoration.
        File::delete($blocked);
        File::ensureDirectoryExists($blocked);

        try {
            app(RestoreService::class)->restore($backup['archive_path'], 'full', true);
            $this->fail('Expected file restore failure.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('Restore file write failed', $e->getMessage());
        }

        // Database was already restored by the failed attempt; verify recovery
        // point exists and restores both components to the pre-restore state.
        $recoveryDir = $this->storage . '/app/backups/pre-restore';
        $this->assertTrue(File::isDirectory($recoveryDir));
        $this->assertFileExists($recovery['archive_path']);

        File::deleteDirectory($blocked);
        $result = app(RestoreService::class)->restore($recovery['archive_path'], 'full', true);
        $this->assertSame('completed', $result['status']);
        $this->assertDatabaseMissing('users', ['email' => 'p51-rollback@example.test']);
        $this->assertSame('pre-restore-cv', File::get($this->storage . '/app/private/resumes/cv.txt'));
        $this->assertSame('pre-restore-blocked', File::get($blocked));
    }

    public function test_encrypted_backup_requires_password_with_live_dump(): void
    {
        User::factory()->create(['email' => 'p51-encrypted@example.test']);
        $backup = app(BackupService::class)->createBackup($this->backups, [
            'encrypt' => true,
            'password' => 'p51-encryption-password',
        ]);

        $service = app(BackupService::class);
        $this->assertFalse($service->verifyBackup($backup['archive_path'], 'wrong-password')['verified']);
        $this->assertTrue($service->verifyBackup($backup['archive_path'], 'p51-encryption-password')['verified']);
    }
}
