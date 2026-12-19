<?php

namespace App\Services;

use App\Models\BackupRecord;
use App\Services\Backup\BackupEncryptionService;
use App\Services\Backup\BackupPolicyService;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Str;
use ZipArchive;

class BackupService
{
    private const FORMAT_VERSION = '1.0';
    private const SCHEMA_VERSION = 2;
    private const SUPPORTED_SCHEMA_MAX = 2;

    public function createBackup(?string $backupDirectory = null, array $options = []): array
    {
        $backupId = 'backup-' . Str::uuid()->toString();
        $policy = app(BackupPolicyService::class);
        $encryption = app(BackupEncryptionService::class);
        $backupRoot = $backupDirectory ?: $policy->destination();
        File::ensureDirectoryExists($backupRoot);

        $capacity = $policy->checkCapacity($backupRoot);
        if (! $capacity['ok']) {
            $this->audit('backup_failed', ['backup_id' => $backupId, 'reason' => $capacity['error']]);
            throw new \RuntimeException('Backup blocked: ' . $capacity['error']);
        }
        $this->audit('backup_started', ['backup_id' => $backupId]);

        $workDir = $backupRoot . DIRECTORY_SEPARATOR . '.work-' . $backupId;
        File::ensureDirectoryExists($workDir . '/database');
        File::ensureDirectoryExists($workDir . '/files/private');
        File::ensureDirectoryExists($workDir . '/files/public');

        $includedFiles = [];

        $databaseMetadata = $this->backupDatabase($workDir . '/database', $includedFiles, app(BackupPolicyService::class));

        foreach (['private', 'public'] as $diskArea) {
            $source = storage_path('app/' . $diskArea);
            if (! File::isDirectory($source)) {
                continue;
            }

            $this->copyDirectory($source, $workDir . '/files/' . $diskArea, $includedFiles, 'files/' . $diskArea);
        }

        $settingsPath = storage_path('app/settings.json');
        if (File::exists($settingsPath)) {
            File::copy($settingsPath, $workDir . '/settings.json');
            $includedFiles[] = $this->fileEntry('settings.json', $workDir . '/settings.json');
        }

        if (BackupRecord::where('backup_id', $backupId)->exists()) {
            throw new \RuntimeException('Backup duplicate detected: ' . $backupId);
        }

        $encrypt = (bool) ($options['encrypt'] ?? $encryption->enabled());
        $password = (string) ($options['password'] ?? config('backup.encryption.passphrase', ''));
        if ($encrypt && $password === '') {
            throw new \InvalidArgumentException('Encrypted backups require a password.');
        }

        $manifest = [
            'backup_id' => $backupId,
            'format_version' => self::FORMAT_VERSION,
            'schema_version' => self::SCHEMA_VERSION,
            'application_version' => config('app.version', '0.1.0'),
            'created_at' => now()->toIso8601String(),
            'database' => array_merge($databaseMetadata, [
                'schema_version' => (string) config('app.version', '0.1.0'),
                'component_status' => 'included',
            ]),
            'included_files' => $includedFiles,
            'component_status' => [
                'database' => 'included',
                'files' => 'included',
                'settings' => File::exists($workDir . '/settings.json') ? 'included' : 'absent',
            ],
            'completeness' => 'complete',
            'compatibility' => [
                'format_version' => self::FORMAT_VERSION,
                'schema_min' => 1,
                'schema_max' => self::SUPPORTED_SCHEMA_MAX,
                'application_version' => config('app.version', '0.1.0'),
            ],
            'restore_prerequisites' => ['verified_manifest', 'matching_database_driver', 'explicit_confirmation'],
            'encryption' => $encrypt
                ? ['status' => 'encrypted', 'cipher' => 'aes-256-gcm', 'kdf' => 'argon2id', 'password_required' => true]
                : ['status' => 'none', 'password_required' => false],
            'aggregate_sha256' => $this->aggregateHash($includedFiles),
        ];

        File::put($workDir . '/manifest.json', json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE));

        $plainPath = $backupRoot . DIRECTORY_SEPARATOR . $backupId . '.zip';
        $archivePath = $encrypt
            ? $backupRoot . DIRECTORY_SEPARATOR . $backupId . '.applymatebak'
            : $plainPath;
        if (File::exists($archivePath) || File::exists($plainPath)) {
            throw new \RuntimeException('Backup archive already exists; refusing to overwrite.');
        }
        $this->createArchive($workDir, $plainPath);

        if ($encrypt) {
            $envelope = $encryption->encryptFile($plainPath, $password);
            File::put($archivePath, json_encode($envelope, JSON_UNESCAPED_SLASHES));
            File::delete($plainPath);
        }

        File::deleteDirectory($workDir);

        $record = BackupRecord::create([
            'backup_id' => $backupId,
            'status' => 'created',
            'format_version' => self::FORMAT_VERSION,
            'application_version' => config('app.version', '0.1.0'),
            'archive_path' => $archivePath,
            'size_bytes' => filesize($archivePath),
            'database_driver' => $databaseMetadata['driver'] ?? null,
            'manifest' => $manifest,
            'included_files' => $includedFiles,
        ]);

        $verification = $this->verifyBackup($archivePath, $encrypt ? $password : null);
        if (! $verification['verified']) {
            $record->update(['status' => 'invalid']);
            $this->audit('backup_failed', ['backup_id' => $backupId, 'reason' => $verification['error']]);
            throw new \RuntimeException('Backup verification failed: ' . $verification['error']);
        }

        $record->update(['status' => 'verified', 'verified_at' => now()]);
        $this->audit('backup_completed', ['backup_id' => $backupId, 'encrypted' => $encrypt]);

        // Optional secondary destinations (config backup.destination_paths):
        // copy the finished, verified archive so a primary-disk loss does
        // not lose the backup. The BackupRecord stays canonical.
        $copies = [];
        foreach ((array) config('backup.destination_paths', []) as $extraDir) {
            $extraDir = rtrim((string) $extraDir, '/\\');
            if ($extraDir === '' || $extraDir === rtrim($backupRoot, '/\\')) {
                continue;
            }
            File::ensureDirectoryExists($extraDir);
            $target = $extraDir . DIRECTORY_SEPARATOR . basename($archivePath);
            if (! File::exists($target)) {
                File::copy($archivePath, $target);
            }
            $copies[] = $target;
        }
        if ($copies !== []) {
            $this->audit('backup_copied', ['backup_id' => $backupId, 'copies' => count($copies)]);
        }

        return [
            'backup_id' => $backupId,
            'archive_path' => $archivePath,
            'record' => $record->fresh(),
            'verification' => $verification,
            'encrypted' => $encrypt,
            'copies' => $copies,
        ];
    }

    public function verifyBackup(string $archivePath, ?string $password = null): array
    {
        if (! File::exists($archivePath)) {
            return ['verified' => false, 'error' => 'archive missing'];
        }

        $encryption = app(BackupEncryptionService::class);
        $tempArchive = null;
        $scanPath = $archivePath;
        if ($encryption->isEncrypted($archivePath)) {
            if ($password === null || $password === '') {
                return ['verified' => false, 'error' => 'encryption_password_required'];
            }
            $tempArchive = tempnam(sys_get_temp_dir(), 'applymate-verify-');
            if ($tempArchive === false) {
                return ['verified' => false, 'error' => 'unable_to_prepare_verification'];
            }
            try {
                $envelope = json_decode((string) File::get($archivePath), true);
                if (! is_array($envelope)) {
                    return ['verified' => false, 'error' => 'invalid_encrypted_envelope'];
                }
                $encryption->decryptToFile($envelope, $password, $tempArchive);
                $scanPath = $tempArchive;
            } catch (\Throwable $e) {
                File::delete($tempArchive);
                return ['verified' => false, 'error' => $e->getMessage()];
            }
        }

        try {
            return $this->verifyPlainArchive($scanPath);
        } finally {
            if ($tempArchive !== null) {
                File::delete($tempArchive);
            }
        }
    }

    private function verifyPlainArchive(string $path): array
    {
        $zip = new ZipArchive();
        if ($zip->open($path) !== true) {
            return ['verified' => false, 'error' => 'archive unreadable'];
        }

        $unsafe = $this->assertSafeArchiveEntries($zip);
        if ($unsafe !== null) {
            $zip->close();

            return ['verified' => false, 'error' => $unsafe];
        }

        $oversized = $this->assertArchiveExpansionWithinLimit($zip);
        if ($oversized !== null) {
            $zip->close();

            return ['verified' => false, 'error' => $oversized];
        }

        $manifestJson = $zip->getFromName('manifest.json');
        if ($manifestJson === false) {
            $zip->close();
            return ['verified' => false, 'error' => 'manifest missing'];
        }

        $manifest = json_decode($manifestJson, true);
        if (! is_array($manifest) || empty($manifest['backup_id']) || empty($manifest['included_files']) || ! is_array($manifest['included_files'])) {
            $zip->close();
            return ['verified' => false, 'error' => 'manifest invalid'];
        }

        foreach ($manifest['included_files'] as $entry) {
            if (! is_array($entry) || empty($entry['path']) || empty($entry['sha256'])) {
                $zip->close();
                return ['verified' => false, 'error' => 'invalid file entry'];
            }

            if (! $this->entryNameIsSafe((string) $entry['path'])) {
                $zip->close();
                return ['verified' => false, 'error' => 'unsafe file entry: ' . $entry['path']];
            }

            $content = $zip->getFromName($entry['path']);
            if ($content === false) {
                $zip->close();
                return ['verified' => false, 'error' => 'missing file: ' . $entry['path']];
            }

            if (! hash_equals((string) $entry['sha256'], hash('sha256', $content))) {
                $zip->close();
                return ['verified' => false, 'error' => 'checksum mismatch: ' . $entry['path']];
            }

            if (strlen($content) !== (int) ($entry['size_bytes'] ?? strlen($content))) {
                $zip->close();
                return ['verified' => false, 'error' => 'size mismatch: ' . $entry['path']];
            }
        }

        if (($manifest['aggregate_sha256'] ?? null) !== $this->aggregateHash($manifest['included_files'])) {
            $zip->close();
            return ['verified' => false, 'error' => 'aggregate mismatch'];
        }

        $zip->close();

        return ['verified' => true, 'error' => null, 'manifest' => $manifest];
    }

    /**
     * Reject absolute paths, drive letters, traversal segments and ambiguous
     * separators before any archive is extracted.
     */
    public function assertSafeArchiveEntries(ZipArchive $zip): ?string
    {
        for ($index = 0; $index < $zip->numFiles; $index++) {
            $name = $zip->getNameIndex($index);
            if ($name === false || ! $this->entryNameIsSafe($name)) {
                return 'unsafe archive entry: ' . (string) $name;
            }
        }

        return null;
    }

    /**
     * Guard against decompression bombs by capping the total uncompressed
     * size declared by an archive before it is extracted.
     */
    public function assertArchiveExpansionWithinLimit(ZipArchive $zip, ?int $maxBytes = null): ?string
    {
        $maxBytes ??= max(1, (int) config('backup.max_uncompressed_bytes', 4294967296));

        $total = 0;
        for ($index = 0; $index < $zip->numFiles; $index++) {
            $stat = $zip->statIndex($index);
            if ($stat === false) {
                return 'unreadable archive entry at index ' . $index;
            }
            $total += (int) ($stat['size'] ?? 0);
            if ($total > $maxBytes) {
                return 'archive expands beyond the allowed limit';
            }
        }

        return null;
    }

    /**
     * Copy an archive entry stream while enforcing a hard byte budget, so a
     * crafted archive whose declared sizes lie cannot exhaust the disk.
     *
     * @param resource $input
     * @param resource $output
     */
    public function copyStreamWithLimit($input, $output, int $maxBytes): int
    {
        $copied = 0;
        while (! feof($input)) {
            $chunk = fread($input, 1048576);
            if ($chunk === false) {
                throw new \RuntimeException('Unable to read archive entry.');
            }
            if ($chunk === '') {
                break;
            }
            $copied += strlen($chunk);
            if ($copied > $maxBytes) {
                throw new \RuntimeException('Archive expansion limit exceeded.');
            }
            if (fwrite($output, $chunk) === false) {
                throw new \RuntimeException('Unable to write extracted file.');
            }
        }

        return $copied;
    }

    public function entryNameIsSafe(string $name): bool
    {
        if ($name === '' || strlen($name) > 1024) {
            return false;
        }

        if (str_contains($name, "\0") || str_contains($name, '\\')) {
            return false;
        }

        if (preg_match('/[\x00-\x1F]/', $name) === 1) {
            return false;
        }

        if (str_starts_with($name, '/') || preg_match('/^[A-Za-z]:/', $name) === 1) {
            return false;
        }

        foreach (explode('/', rtrim($name, '/')) as $segment) {
            if ($segment === '' || $segment === '.' || $segment === '..') {
                return false;
            }
        }

        return true;
    }

    private function backupDatabase(string $targetDir, array &$includedFiles, BackupPolicyService $policy): array
    {
        $driver = (string) config('database.default', 'sqlite');
        $connection = (array) config('database.connections.' . $driver, []);

        if ($driver === 'sqlite') {
            $database = (string) ($connection['database'] ?? '');
            if ($database === ':memory:' || $database === '') {
                throw new \RuntimeException('SQLite in-memory databases cannot be backed up as a file.');
            }

            if (! File::exists($database)) {
                throw new \RuntimeException('SQLite database file does not exist.');
            }

            $target = $targetDir . '/database.sqlite';
            File::copy($database, $target);
            $includedFiles[] = $this->fileEntry('database/database.sqlite', $target);

            return [
                'driver' => 'sqlite',
                'database' => basename($database),
                'method' => 'file_copy',
            ];
        }

        if (in_array($driver, ['mysql', 'mariadb'], true)) {
            $host = (string) ($connection['host'] ?? '127.0.0.1');
            $port = (string) ($connection['port'] ?? 3306);
            $database = (string) ($connection['database'] ?? '');
            $username = (string) ($connection['username'] ?? '');
            $password = (string) ($connection['password'] ?? '');

            if ($database === '') {
                throw new \RuntimeException('Database name is not configured for backup.');
            }

            $target = $targetDir . '/dump.sql';
            $mysqldump = (string) (config('database.connections.' . $driver . '.dump_path') ?? '')
                ?: ($policy->findBinary('dump') ?? '');
            if ($mysqldump === '' || ! File::exists($mysqldump)) {
                throw new \RuntimeException('No qualified MariaDB dump binary was discovered.');
            }

            // Credentials are passed through a short-lived defaults file so
            // the password never appears on the process command line.
            $credentialFile = tempnam(sys_get_temp_dir(), 'applymate-dump-');
            if ($credentialFile === false) {
                throw new \RuntimeException('Unable to prepare database backup credentials.');
            }
            @chmod($credentialFile, 0600);
            $lines = ["[client]", "host={$host}", "port={$port}", "user={$username}"];
            if ($password !== '') {
                $lines[] = "password={$password}";
            }
            File::put($credentialFile, implode("\n", $lines) . "\n");

            $command = [
                $mysqldump,
                '--defaults-extra-file=' . $credentialFile,
                '--single-transaction',
                '--quick',
                '--routines',
                '--triggers',
                '--events',
                '--default-character-set=utf8mb4',
                '--result-file=' . $target,
                $database,
            ];

            try {
                $process = proc_open($command, [
                    1 => ['pipe', 'w'],
                    2 => ['pipe', 'w'],
                ], $pipes);

                if (! is_resource($process)) {
                    throw new \RuntimeException('Unable to start database backup process.');
                }

                fclose($pipes[1]);
                $stderr = stream_get_contents($pipes[2]);
                fclose($pipes[2]);
                $exitCode = proc_close($process);
            } finally {
                @unlink($credentialFile);
            }

            if ($exitCode !== 0 || ! File::exists($target) || filesize($target) === 0) {
                throw new \RuntimeException('Database backup failed: ' . trim((string) $stderr));
            }

            $includedFiles[] = $this->fileEntry('database/dump.sql', $target);

            return [
                'driver' => $driver,
                'database' => $database,
                'method' => 'mysqldump',
            ];
        }

        throw new \RuntimeException('Unsupported database driver for backup: ' . $driver);
    }

    private function copyDirectory(string $source, string $target, array &$includedFiles, string $prefix): void
    {
        File::ensureDirectoryExists($target);

        foreach (File::allFiles($source) as $file) {
            $relative = substr($file->getRealPath(), strlen(rtrim($source, DIRECTORY_SEPARATOR)) + 1);
            $relative = str_replace(DIRECTORY_SEPARATOR, '/', $relative);
            $destination = $target . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $relative);
            File::ensureDirectoryExists(dirname($destination));
            File::copy($file->getRealPath(), $destination);
            $includedFiles[] = $this->fileEntry($prefix . '/' . $relative, $destination);
        }
    }

    private function fileEntry(string $relativePath, string $absolutePath): array
    {
        return [
            'path' => $relativePath,
            'size_bytes' => filesize($absolutePath),
            'sha256' => hash_file('sha256', $absolutePath),
        ];
    }

    private function aggregateHash(array $entries): string
    {
        $canonical = '';
        foreach (collect($entries)->sortBy('path') as $entry) {
            $canonical .= $entry['path'] . ':' . $entry['size_bytes'] . ':' . $entry['sha256'] . "\n";
        }

        return hash('sha256', $canonical);
    }

    private function createArchive(string $sourceDir, string $archivePath): void
    {
        $zip = new ZipArchive();
        if ($zip->open($archivePath, ZipArchive::CREATE | ZipArchive::OVERWRITE) !== true) {
            throw new \RuntimeException('Unable to create backup archive.');
        }

        $files = new \RecursiveIteratorIterator(
            new \RecursiveDirectoryIterator($sourceDir, \FilesystemIterator::SKIP_DOTS),
            \RecursiveIteratorIterator::LEAVES_ONLY
        );

        foreach ($files as $file) {
            if (! $file->isFile()) {
                continue;
            }

            $relative = substr($file->getPathname(), strlen(rtrim($sourceDir, DIRECTORY_SEPARATOR)) + 1);
            $relative = str_replace(DIRECTORY_SEPARATOR, '/', $relative);
            $zip->addFile($file->getRealPath(), $relative);
        }

        if ($zip->close() !== true) {
            throw new \RuntimeException('Unable to finalize backup archive.');
        }
    }

    /** @return list<array<string, mixed>> */
    public function listBackups(): array
    {
        return BackupRecord::query()->orderByDesc('id')->get()->map(fn (BackupRecord $record) => [
            'backup_id' => $record->backup_id,
            'status' => $record->status,
            'archive_path' => $record->archive_path,
            'size_bytes' => $record->size_bytes,
            'created_at' => optional($record->created_at)->toIso8601String(),
            'encryption' => $record->manifest['encryption']['status'] ?? 'none',
        ])->all();
    }

    /** @return array<string, mixed> */
    public function status(): array
    {
        $policy = app(BackupPolicyService::class);
        $records = BackupRecord::query()->get();

        return [
            'destination' => $policy->destination(),
            'backup_count' => $records->count(),
            'total_bytes' => (int) $records->sum('size_bytes'),
            'verified_count' => $records->where('status', 'verified')->count(),
            'schedule_enabled' => $policy->scheduleEnabled(),
            'retention_enabled' => $policy->retentionEnabled(),
            'encryption' => app(BackupEncryptionService::class)->metadata(),
        ];
    }

    /**
     * Retention preview never deletes. Deletion requires both explicit config
     * opt-in and a per-call confirmation.
     *
     * @return array<string, mixed>
     */
    public function prune(bool $confirm = false): array
    {
        $policy = app(BackupPolicyService::class);
        if (! $policy->retentionEnabled()) {
            return ['applied' => false, 'reason' => 'retention_disabled', 'candidates' => []];
        }
        $cutoff = now()->subDays($policy->retentionDays());
        $candidates = BackupRecord::query()->where('created_at', '<', $cutoff)->get()->map(
            fn (BackupRecord $record) => ['backup_id' => $record->backup_id, 'archive_path' => $record->archive_path]
        )->all();

        if (! $confirm) {
            return ['applied' => false, 'reason' => 'confirmation_required', 'candidates' => $candidates];
        }
        foreach ($candidates as $candidate) {
            $record = BackupRecord::where('backup_id', $candidate['backup_id'])->first();
            if ($record === null) {
                continue;
            }
            $path = (string) $record->archive_path;
            $destinationPrefix = rtrim($policy->destination(), DIRECTORY_SEPARATOR) . DIRECTORY_SEPARATOR;
            if (File::exists($path) && str_starts_with($path, $destinationPrefix)) {
                File::delete($path);
            }
            $record->delete();
            $this->audit('backup_pruned', ['backup_id' => $candidate['backup_id']]);
        }

        return ['applied' => true, 'reason' => null, 'candidates' => $candidates];
    }

    private function audit(string $event, array $context): void
    {
        $safe = [];
        foreach (['backup_id', 'reason', 'encrypted'] as $key) {
            if (array_key_exists($key, $context)) {
                $safe[$key] = $context[$key];
            }
        }
        $path = (string) config('backup.audit_log', storage_path('logs/backup-audit.log'));
        File::ensureDirectoryExists(dirname($path));
        File::append($path, json_encode([
            'at' => now()->toIso8601String(),
            'event' => $event,
            'context' => $safe,
        ], JSON_UNESCAPED_SLASHES) . "\n");
    }
}
