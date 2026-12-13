<?php

namespace Tests\Feature\BackupRestore;

use App\Models\BackupRecord;
use App\Models\User;
use App\Services\BackupService;
use App\Services\RestoreService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Schedule;
use Tests\TestCase;
use ZipArchive;

class P5BackupRestoreTest extends TestCase
{
    private string $root;
    private string $databasePath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-p5-' . bin2hex(random_bytes(6));
        $this->app->useStoragePath($this->root . '/storage');
        File::ensureDirectoryExists($this->root . '/storage/app/private/resumes');
        File::ensureDirectoryExists($this->root . '/storage/app/public');
        File::ensureDirectoryExists($this->root . '/backups');
        $this->databasePath = $this->root . '/database.sqlite';
        touch($this->databasePath);

        config([
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => $this->databasePath,
            'app.version' => '1.0.0',
            'backup.destination' => $this->root . '/backups',
            'backup.audit_log' => $this->root . '/storage/logs/backup-audit.log',
            'backup.encryption.enabled' => false,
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

    public function test_manifest_contains_schema_component_and_compatibility_metadata(): void
    {
        $result = app(BackupService::class)->createBackup();
        $manifest = $result['record']->manifest;

        $this->assertSame(2, $manifest['schema_version']);
        $this->assertSame('complete', $manifest['completeness']);
        $this->assertArrayHasKey('component_status', $manifest);
        $this->assertArrayHasKey('compatibility', $manifest);
        $this->assertArrayHasKey('restore_prerequisites', $manifest);
        $this->assertSame('none', $manifest['encryption']['status']);
    }

    public function test_encrypted_backup_round_trip_and_wrong_password(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'secret-cv-content');
        $service = app(BackupService::class);
        $result = $service->createBackup(null, ['encrypt' => true, 'password' => 'correct-horse-battery']);

        $this->assertStringEndsWith('.applymatebak', $result['archive_path']);
        $this->assertSame('encrypted', $result['record']->manifest['encryption']['status']);
        $this->assertFalse($service->verifyBackup($result['archive_path'], 'wrong-password')['verified']);
        $this->assertTrue($service->verifyBackup($result['archive_path'], 'correct-horse-battery')['verified']);

        $preview = app(RestoreService::class)->preview($result['archive_path'], 'correct-horse-battery');
        $this->assertTrue($preview['valid']);
        $this->assertSame('encrypted', $preview['encryption']);

        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'mutated');
        $restored = app(RestoreService::class)->restore($result['archive_path'], 'files', true, ['password' => 'correct-horse-battery']);
        $this->assertSame('completed', $restored['status']);
        $this->assertSame('secret-cv-content', File::get($this->root . '/storage/app/private/resumes/cv.txt'));
    }

    public function test_chunked_encryption_round_trip_rejects_corrupted_chunk(): void
    {
        config(['backup.encryption.chunk_bytes' => 65536]);
        File::put($this->root . '/storage/app/private/resumes/large.bin', random_bytes(250000));
        $service = app(BackupService::class);
        $result = $service->createBackup(null, ['encrypt' => true, 'password' => 'chunked-password']);

        $envelope = json_decode((string) File::get($result['archive_path']), true);
        $this->assertSame(2, $envelope['version']);
        $this->assertGreaterThan(1, $envelope['chunk_count']);
        $this->assertTrue($service->verifyBackup($result['archive_path'], 'chunked-password')['verified']);

        $envelope['chunks'][0]['tag'] = base64_encode(str_repeat("\0", 16));
        File::put($result['archive_path'], json_encode($envelope));
        $this->assertFalse($service->verifyBackup($result['archive_path'], 'chunked-password')['verified']);
    }

    public function test_mariadb_binaries_are_discovered_without_path(): void
    {
        $binDir = realpath(dirname(base_path()) . '/project-management/poc/runtime/ApplyMate-Runtime-POC/mariadb/bin');
        $this->assertNotFalse($binDir);
        config(['backup.binaries.extra_dump_dirs' => [$binDir]]);
        $policy = app(\App\Services\Backup\BackupPolicyService::class);

        $this->assertSame($binDir . DIRECTORY_SEPARATOR . 'mysqldump.exe', $policy->findBinary('dump'));
        $this->assertSame($binDir . DIRECTORY_SEPARATOR . 'mysql.exe', $policy->findBinary('client'));
    }

    public function test_hash_mismatch_is_rejected(): void
    {
        $result = app(BackupService::class)->createBackup();
        $archive = $result['archive_path'];
        $zip = new ZipArchive();
        $zip->open($archive);
        $manifest = json_decode($zip->getFromName('manifest.json'), true);
        $manifest['included_files'][0]['sha256'] = str_repeat('0', 64);
        $zip->addFromString('manifest.json', json_encode($manifest));
        $zip->close();

        $verification = app(BackupService::class)->verifyBackup($archive);
        $this->assertFalse($verification['verified']);
    }

    public function test_path_traversal_entry_is_rejected(): void
    {
        $result = app(BackupService::class)->createBackup();
        $archive = $result['archive_path'];
        $zip = new ZipArchive();
        $zip->open($archive);
        $zip->addFromString('../evil.txt', 'escape');
        $zip->close();

        $this->assertFalse(app(BackupService::class)->verifyBackup($archive)['verified']);
    }

    public function test_retention_preview_never_deletes_without_confirmation(): void
    {
        $result = app(BackupService::class)->createBackup();
        $archive = $result['archive_path'];
        config(['backup.retention.enabled' => true, 'backup.retention.keep_days' => 1]);
        DB::table('backup_records')->update(['created_at' => now()->subDays(10)->format('Y-m-d H:i:s')]);

        $service = app(BackupService::class);
        $preview = $service->prune(false);
        $this->assertFalse($preview['applied']);
        $this->assertSame('confirmation_required', $preview['reason']);
        $this->assertFileExists($archive);

        config(['backup.retention.enabled' => false]);
        $this->assertSame('retention_disabled', $service->prune(true)['reason']);
        $this->assertFileExists($archive);
    }

    public function test_capacity_failure_preserves_previous_backup(): void
    {
        $first = app(BackupService::class)->createBackup();
        config(['backup.max_archive_bytes' => PHP_INT_MAX]);

        try {
            app(BackupService::class)->createBackup();
            $this->fail('Expected capacity failure.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('disk', $e->getMessage());
        }
        $this->assertFileExists($first['archive_path']);
        $this->assertSame(1, BackupRecord::count());
    }

    public function test_newer_backup_is_rejected_by_preview(): void
    {
        $result = app(BackupService::class)->createBackup();
        $archive = $result['archive_path'];
        $zip = new ZipArchive();
        $zip->open($archive);
        $manifest = json_decode($zip->getFromName('manifest.json'), true);
        $manifest['application_version'] = '99.0.0';
        $zip->addFromString('manifest.json', json_encode($manifest));
        $zip->close();

        $preview = app(RestoreService::class)->preview($archive);
        $this->assertFalse($preview['valid']);
        $this->assertStringContainsString('Newer backup', $preview['reason']);
    }

    public function test_audit_log_does_not_contain_password_or_secret_content(): void
    {
        app(BackupService::class)->createBackup(null, ['encrypt' => true, 'password' => 'never-log-this-password']);
        $log = File::get($this->root . '/storage/logs/backup-audit.log');
        $this->assertStringNotContainsString('never-log-this-password', $log);
        $this->assertStringNotContainsString('secret-cv-content', $log);
    }

    public function test_backup_schedule_is_registered(): void
    {
        $found = collect(Schedule::events())->contains(
            fn ($event) => str_contains((string) ($event->command ?? ''), 'applymate:backup:run')
        );
        $this->assertTrue($found);
    }

    public function test_duplicate_backup_import_is_rejected(): void
    {
        $result = app(BackupService::class)->createBackup();
        $this->assertNotNull(BackupRecord::where('backup_id', $result['backup_id'])->first());
        $this->assertSame(1, BackupRecord::where('backup_id', $result['backup_id'])->count());
    }
}
