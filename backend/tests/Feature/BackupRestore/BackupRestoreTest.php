<?php

namespace Tests\Feature\BackupRestore;

use App\Models\BackupRecord;
use App\Models\User;
use App\Services\BackupService;
use App\Services\RestoreService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;
use ZipArchive;

class BackupRestoreTest extends TestCase
{
    private string $root;

    private string $databasePath;

    protected function setUp(): void
    {
        parent::setUp();

        $this->root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-backup-' . bin2hex(random_bytes(6));
        $this->app->useStoragePath($this->root . DIRECTORY_SEPARATOR . 'storage');
        File::ensureDirectoryExists($this->root . '/storage/app/private/resumes');
        File::ensureDirectoryExists($this->root . '/storage/app/public');

        $this->databasePath = $this->root . DIRECTORY_SEPARATOR . 'database.sqlite';
        touch($this->databasePath);

        config([
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => $this->databasePath,
            'app.version' => '1.0.0',
            'updates.require_recovery_point' => true,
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

    public function test_backup_create_verify_and_restore_round_trip(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'original-cv');
        File::put($this->root . '/storage/app/settings.json', '{"theme":"dark"}');

        $user = User::factory()->create(['email' => 'roundtrip@example.test']);

        $service = app(BackupService::class);
        $result = $service->createBackup();

        $this->assertTrue($result['verification']['verified']);
        $this->assertFileExists($result['archive_path']);
        $this->assertSame('verified', $result['record']->status);
        $this->assertSame('sqlite', $result['record']->database_driver);

        $manifest = $result['record']->manifest;
        $this->assertSame('1.0', $manifest['format_version']);
        $this->assertSame('1.0.0', $manifest['application_version']);
        $this->assertNotEmpty($manifest['aggregate_sha256']);
        $paths = array_column($manifest['included_files'], 'path');
        $this->assertContains('database/database.sqlite', $paths);
        $this->assertContains('files/private/resumes/cv.txt', $paths);
        $this->assertContains('settings.json', $paths);

        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'mutated');
        File::delete($this->root . '/storage/app/settings.json');
        $user->delete();
        $this->assertDatabaseMissing('users', ['email' => 'roundtrip@example.test']);

        $restore = app(RestoreService::class)->restore($result['archive_path'], 'full', true);

        $this->assertContains('database', $restore['restored']);
        $this->assertContains('files', $restore['restored']);
        $this->assertContains('settings', $restore['restored']);
        $this->assertSame('original-cv', File::get($this->root . '/storage/app/private/resumes/cv.txt'));
        $this->assertSame('{"theme":"dark"}', File::get($this->root . '/storage/app/settings.json'));
        $this->assertGreaterThan(0, $restore['database_tables']);
        $this->assertDatabaseHas('users', ['email' => 'roundtrip@example.test']);
        $this->assertNotNull($restore['safety_backup']);
        $this->assertFileExists($restore['safety_backup']);
    }

    public function test_tampered_archive_is_rejected(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'original');

        $result = app(BackupService::class)->createBackup();
        $archive = $result['archive_path'];

        $zip = new ZipArchive();
        $this->assertTrue($zip->open($archive) === true);
        $zip->deleteName('files/private/resumes/cv.txt');
        $zip->addFromString('files/private/resumes/cv.txt', 'tampered');
        $zip->close();

        $verification = app(BackupService::class)->verifyBackup($archive);

        $this->assertFalse($verification['verified']);
        $this->assertStringContainsString('checksum mismatch', (string) $verification['error']);
    }

    public function test_archive_with_path_traversal_is_rejected(): void
    {
        $archive = $this->root . '/traversal.zip';
        $zip = new ZipArchive();
        $this->assertTrue($zip->open($archive, ZipArchive::CREATE | ZipArchive::OVERWRITE) === true);
        $zip->addFromString('../evil.txt', 'owned');
        $zip->addFromString('manifest.json', json_encode([
            'backup_id' => 'backup-evil',
            'included_files' => [],
        ]));
        $zip->close();

        $verification = app(BackupService::class)->verifyBackup($archive);

        $this->assertFalse($verification['verified']);
        $this->assertStringContainsString('unsafe archive entry', (string) $verification['error']);
    }

    public function test_restore_requires_explicit_confirmation(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'original');
        $result = app(BackupService::class)->createBackup();

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('explicit confirmation');

        app(RestoreService::class)->restore($result['archive_path'], 'full');
    }

    public function test_backup_and_update_routes_are_admin_only(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => false]));

        $this->getJson('/api/v1/backups')->assertStatus(403);
        $this->getJson('/api/v1/updates/status')->assertStatus(403);
    }

    public function test_admin_can_list_import_and_export_backups(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'original');
        $created = app(BackupService::class)->createBackup();

        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $this->getJson('/api/v1/backups')
            ->assertOk()
            ->assertJsonPath('data.data.0.backup_id', $created['backup_id']);

        $this->getJson('/api/v1/backups/' . $created['backup_id'])
            ->assertOk()
            ->assertJsonPath('data.backup_id', $created['backup_id']);

        $export = $this->getJson('/api/v1/backups/' . $created['backup_id'] . '/export')->assertOk();
        $this->assertFileExists($export->json('export_path'));

        BackupRecord::where('backup_id', $created['backup_id'])->delete();

        $this->postJson('/api/v1/backups/import', ['path' => $created['archive_path']])
            ->assertStatus(201)
            ->assertJsonPath('data.backup_id', $created['backup_id']);
    }

    public function test_restore_endpoint_requires_confirmation_token(): void
    {
        File::put($this->root . '/storage/app/private/resumes/cv.txt', 'original');
        $created = app(BackupService::class)->createBackup();

        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $this->postJson('/api/v1/backups/restore', ['path' => $created['archive_path']])
            ->assertStatus(422)
            ->assertJsonValidationErrors('confirm');

        $this->postJson('/api/v1/backups/restore', [
            'path' => $created['archive_path'],
            'mode' => 'files',
            'confirm' => 'RESTORE',
        ])->assertOk()->assertJsonPath('mode', 'files');
    }
}
