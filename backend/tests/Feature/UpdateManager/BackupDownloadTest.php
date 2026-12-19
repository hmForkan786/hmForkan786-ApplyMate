<?php

namespace Tests\Feature\UpdateManager;

use App\Models\BackupRecord;
use App\Models\User;
use App\Services\Backup\BackupEncryptionService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Storage;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;
use ZipArchive;

class BackupDownloadTest extends TestCase
{
    use RefreshDatabase;

    private string $archivePath;

    protected function setUp(): void
    {
        parent::setUp();

        $content = 'download-test-content';
        $this->archivePath = sys_get_temp_dir().'/applymate-download-test-'.bin2hex(random_bytes(6)).'.zip';

        $zip = new ZipArchive();
        $this->assertTrue($zip->open($this->archivePath, ZipArchive::CREATE | ZipArchive::OVERWRITE) === true);
        $zip->addFromString('files/a.txt', $content);
        $entrySha = hash('sha256', $content);
        $zip->addFromString('manifest.json', json_encode([
            'backup_id' => 'backup-download-test-1',
            'included_files' => [[
                'path' => 'files/a.txt',
                'sha256' => $entrySha,
                'size_bytes' => strlen($content),
            ]],
            'aggregate_sha256' => hash('sha256', "files/a.txt:".strlen($content).":{$entrySha}\n"),
        ]));
        $zip->close();
    }

    protected function tearDown(): void
    {
        if (isset($this->archivePath) && File::exists($this->archivePath)) {
            File::delete($this->archivePath);
        }
        parent::tearDown();
    }

    private function makeRecord(string $archivePath): BackupRecord
    {
        return BackupRecord::create([
            'backup_id' => 'backup-download-test-1',
            'status' => 'verified',
            'format_version' => '1',
            'application_version' => '0.1.0',
            'archive_path' => $archivePath,
            'size_bytes' => filesize($archivePath),
            'database_driver' => 'mysql',
            'manifest' => ['backup_id' => 'backup-download-test-1'],
            'included_files' => [],
            'verified_at' => now(),
        ]);
    }

    public function test_backup_download_streams_verified_archive(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));
        $record = $this->makeRecord($this->archivePath);

        $response = $this->get('/api/v1/backups/'.$record->backup_id.'/download');

        $response->assertOk();
        $this->assertStringContainsString(
            basename($this->archivePath),
            (string) $response->headers->get('content-disposition'),
        );
        $this->assertSame(
            hash_file('sha256', $this->archivePath),
            hash_file('sha256', $response->baseResponse->getFile()->getPathname()),
        );
    }

    public function test_chunked_upload_then_import_plain_backup(): void
    {
        Storage::fake('local');
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $bytes = File::get($this->archivePath);
        $half = (int) (strlen($bytes) / 2);
        foreach ([substr($bytes, 0, $half), substr($bytes, $half)] as $index => $part) {
            $this->post('/api/v1/backups/upload-chunk', [
                'upload_id' => 'test-backup-upload-1',
                'index' => $index,
                'total' => 2,
                'chunk' => UploadedFile::fake()->createWithContent('chunk.zip', $part),
            ])->assertOk()->assertJson(['received' => true]);
        }

        $complete = $this->postJson('/api/v1/backups/upload-complete', [
            'upload_id' => 'test-backup-upload-1',
            'total' => 2,
            'filename' => 'backup-download-test-1.zip',
        ])->assertOk()
            ->assertJson(['size_bytes' => strlen($bytes), 'sha256' => hash('sha256', $bytes)]);

        $this->postJson('/api/v1/backups/import', ['path' => $complete->json('path')])
            ->assertStatus(201)
            ->assertJsonPath('data.backup_id', 'backup-download-test-1');
        $this->assertDatabaseHas('backup_records', ['backup_id' => 'backup-download-test-1']);
    }

    public function test_import_encrypted_backup_requires_password(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $envelope = app(BackupEncryptionService::class)->encryptFile($this->archivePath, 'test-password-123');
        $encryptedPath = sys_get_temp_dir().'/applymate-import-test-'.bin2hex(random_bytes(6)).'.applymatebak';
        File::put($encryptedPath, json_encode($envelope));

        try {
            $this->postJson('/api/v1/backups/import', ['path' => $encryptedPath])
                ->assertStatus(422)
                ->assertJsonPath('message', 'Encrypted backup: enter the backup password, then click Import again.')
                ->assertJsonPath('reason', 'encryption_password_required');

            $this->postJson('/api/v1/backups/import', [
                'path' => $encryptedPath,
                'password' => 'test-password-123',
            ])->assertStatus(201)
                ->assertJsonPath('data.backup_id', 'backup-download-test-1');
            $this->assertDatabaseHas('backup_records', ['backup_id' => 'backup-download-test-1']);
        } finally {
            File::delete($encryptedPath);
        }
    }

    private function makeEncryptedFixture(): string
    {
        $envelope = app(BackupEncryptionService::class)->encryptFile($this->archivePath, 'test-password-123');
        $path = sys_get_temp_dir().'/applymate-restore-test-'.bin2hex(random_bytes(6)).'.applymatebak';
        File::put($path, json_encode($envelope));

        return $path;
    }

    public function test_restore_encrypted_without_password_returns_clear_422(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));
        $encryptedPath = $this->makeEncryptedFixture();

        try {
            $response = $this->postJson('/api/v1/backups/restore', [
                'path' => $encryptedPath,
                'mode' => 'full',
                'confirm' => 'RESTORE',
            ])->assertStatus(422);

            $this->assertStringContainsString('enter the backup password', (string) $response->json('message'));
        } finally {
            File::delete($encryptedPath);
        }
    }

    public function test_verify_endpoint_accepts_password_for_encrypted_backup(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));
        $encryptedPath = $this->makeEncryptedFixture();

        try {
            $this->postJson('/api/v1/backups/verify', ['path' => $encryptedPath])
                ->assertOk()
                ->assertJson(['verified' => false, 'error' => 'encryption_password_required']);

            $this->postJson('/api/v1/backups/verify', [
                'path' => $encryptedPath,
                'password' => 'test-password-123',
            ])->assertOk()->assertJson(['verified' => true]);
        } finally {
            File::delete($encryptedPath);
        }
    }

    public function test_backup_download_returns_404_when_archive_missing(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));
        $record = $this->makeRecord($this->archivePath);
        File::delete($this->archivePath);

        $this->getJson('/api/v1/backups/'.$record->backup_id.'/download')
            ->assertStatus(404)
            ->assertJson(['message' => 'Backup archive is missing on disk.']);
    }
}
