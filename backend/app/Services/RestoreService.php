<?php

namespace App\Services;

use App\Services\Backup\BackupEncryptionService;
use App\Services\Backup\BackupPolicyService;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use ZipArchive;

class RestoreService
{
    public function restore(string $archivePath, string $mode = 'full', bool $confirmed = false, array $options = []): array
    {
        if (! $confirmed) {
            throw new \RuntimeException('Restore requires explicit confirmation.');
        }

        if (! in_array($mode, ['full', 'database', 'files', 'settings'], true)) {
            throw new \InvalidArgumentException('Unsupported restore mode: ' . $mode);
        }

        $password = isset($options['password']) ? (string) $options['password'] : null;
        $backup = app(BackupService::class);
        $verification = $backup->verifyBackup($archivePath, $password);
        if (! ($verification['verified'] ?? false)) {
            $error = (string) ($verification['error'] ?? 'unknown');
            throw new \RuntimeException($error === 'encryption_password_required'
                ? 'Restore blocked: this backup is encrypted — enter the backup password, then try again.'
                : 'Restore blocked: backup verification failed (' . $error . ').');
        }

        $manifest = $verification['manifest'];
        $this->assertCompatibility($manifest);

        $extractDir = storage_path('app/restore-' . uniqid('', true));
        File::ensureDirectoryExists($extractDir);
        $tempArchive = null;
        $extractSource = $archivePath;
        $encryption = app(BackupEncryptionService::class);

        try {
            if ($encryption->isEncrypted($archivePath)) {
                if ($password === null || $password === '') {
                    throw new \RuntimeException('Restore blocked: encryption password required.');
                }
                $tempArchive = tempnam(sys_get_temp_dir(), 'applymate-restore-');
                if ($tempArchive === false) {
                    throw new \RuntimeException('Restore blocked: unable to prepare decryption.');
                }
                $envelope = json_decode((string) File::get($archivePath), true);
                if (! is_array($envelope)) {
                    throw new \RuntimeException('Restore blocked: invalid encrypted envelope.');
                }
                $encryption->decryptToFile($envelope, $password, $tempArchive);
                $extractSource = $tempArchive;
            }

            $this->extractSafely($extractSource, $extractDir);

            $restored = [];
            $safetyBackup = null;

            if (in_array($mode, ['full', 'database'], true)) {
                $safetyBackup = $this->createSafetyBackup($manifest);
                $this->restoreDatabase($extractDir, $manifest);
                $restored[] = 'database';
            }

            if (in_array($mode, ['full', 'files'], true)) {
                $this->restoreFiles($extractDir);
                $restored[] = 'files';
            }

            if (in_array($mode, ['full', 'settings'], true) && File::exists($extractDir . '/settings.json')) {
                File::ensureDirectoryExists(dirname(storage_path('app/settings.json')));
                File::copy($extractDir . '/settings.json', storage_path('app/settings.json'));
                $restored[] = 'settings';
            }

            $report = [
                'status' => 'completed',
                'mode' => $mode,
                'restored' => $restored,
                'backup_id' => $manifest['backup_id'] ?? null,
                'safety_backup' => $safetyBackup,
                'database_tables' => in_array('database', $restored, true) ? $this->tableCount() : null,
            ];
            $this->writeReport($report);

            return $report;
        } catch (\Throwable $e) {
            $this->writeReport([
                'status' => 'failed',
                'mode' => $mode,
                'backup_id' => $manifest['backup_id'] ?? null,
                'error_class' => get_class($e),
            ]);
            throw $e;
        } finally {
            if ($tempArchive !== null) {
                File::delete($tempArchive);
            }
            File::deleteDirectory($extractDir);
        }
    }

    /** Read-only restore preview; never mutates data. */
    public function preview(string $archivePath, ?string $password = null): array
    {
        $backup = app(BackupService::class);
        $verification = $backup->verifyBackup($archivePath, $password);
        if (! ($verification['verified'] ?? false)) {
            return ['valid' => false, 'reason' => $verification['error'] ?? 'verification_failed'];
        }

        $manifest = $verification['manifest'];
        try {
            $this->assertCompatibility($manifest);
        } catch (\Throwable $e) {
            return ['valid' => false, 'reason' => $e->getMessage(), 'backup_id' => $manifest['backup_id'] ?? null];
        }

        return [
            'valid' => true,
            'backup_id' => $manifest['backup_id'] ?? null,
            'format_version' => $manifest['format_version'] ?? null,
            'schema_version' => $manifest['schema_version'] ?? 1,
            'application_version' => $manifest['application_version'] ?? null,
            'database_driver' => $manifest['database']['driver'] ?? null,
            'encryption' => $manifest['encryption']['status'] ?? 'none',
            'components' => $manifest['component_status'] ?? [],
            'replaces' => ['database', 'files/private', 'files/public', 'settings.json'],
            'requires_confirmation' => true,
        ];
    }

    private function assertCompatibility(array $manifest): void
    {
        $schema = (int) ($manifest['schema_version'] ?? 1);
        if ($schema < 1 || $schema > 2) {
            throw new \RuntimeException('Unsupported backup schema version.');
        }
        $format = (string) ($manifest['format_version'] ?? '1.0');
        if (! in_array($format, ['1.0'], true)) {
            throw new \RuntimeException('Unsupported backup format version: ' . $format);
        }
        $backupApp = (string) ($manifest['application_version'] ?? '');
        $currentApp = (string) config('app.version', '0.1.0');
        if ($backupApp !== '' && version_compare($backupApp, $currentApp, '>')) {
            throw new \RuntimeException('Newer backup is incompatible with the installed application.');
        }
        if (($manifest['completeness'] ?? null) !== 'complete') {
            throw new \RuntimeException('Backup is not complete.');
        }
    }

    private function writeReport(array $report): void
    {
        $directory = storage_path('app/restore-reports');
        File::ensureDirectoryExists($directory);
        $id = preg_replace('/[^A-Za-z0-9-]/', '', (string) ($report['backup_id'] ?? 'unknown')) ?: 'unknown';
        $path = $directory . DIRECTORY_SEPARATOR . 'restore-' . $id . '-' . date('YmdHis') . '.json';
        File::put($path, json_encode($report, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));
    }

    private function extractSafely(string $archivePath, string $extractDir): void
    {
        $zip = new ZipArchive();
        if ($zip->open($archivePath) !== true) {
            throw new \RuntimeException('Unable to open backup archive.');
        }

        try {
            $backup = app(BackupService::class);
            $unsafe = $backup->assertSafeArchiveEntries($zip);
            if ($unsafe !== null) {
                throw new \RuntimeException('Unsafe backup archive: ' . $unsafe);
            }

            $maxBytes = max(1, (int) config('backup.max_uncompressed_bytes', 4294967296));
            $oversized = $backup->assertArchiveExpansionWithinLimit($zip, $maxBytes);
            if ($oversized !== null) {
                throw new \RuntimeException('Unsafe backup archive: ' . $oversized);
            }

            $budget = $maxBytes;
            for ($index = 0; $index < $zip->numFiles; $index++) {
                $name = $zip->getNameIndex($index);
                if ($name === false) {
                    continue;
                }

                $target = $extractDir . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $name);
                if (str_ends_with($name, '/')) {
                    File::ensureDirectoryExists($target);
                    continue;
                }

                File::ensureDirectoryExists(dirname($target));
                $input = $zip->getStream($name);
                if ($input === false) {
                    throw new \RuntimeException('Unable to read archive entry: ' . $name);
                }
                $output = fopen($target, 'wb');
                if ($output === false) {
                    fclose($input);
                    throw new \RuntimeException('Unable to write restore file: ' . $name);
                }
                $budget -= $backup->copyStreamWithLimit($input, $output, $budget);
                fclose($input);
                fclose($output);
            }
        } finally {
            $zip->close();
        }
    }

    /**
     * A safety copy is mandatory unless explicitly relaxed. It protects the
     * user against an accidentally wrong archive.
     */
    private function createSafetyBackup(array $manifest): ?string
    {
        // A verified recovery point is mandatory for database restore. The
        // legacy config flag can no longer disable this safety requirement.
        try {
            $result = app(BackupService::class)->createBackup(
                storage_path('app/backups/pre-restore')
            );
        } catch (\Throwable $exception) {
            throw new \RuntimeException('Restore blocked: safety backup could not be created. ' . $exception->getMessage());
        }

        $path = (string) ($result['archive_path'] ?? '');
        $check = app(BackupService::class)->verifyBackup($path);
        if (! ($check['verified'] ?? false)) {
            throw new \RuntimeException('Restore blocked: safety backup failed verification.');
        }

        return $path;
    }

    private function restoreDatabase(string $extractDir, array $manifest): void
    {
        $driver = $manifest['database']['driver'] ?? config('database.default');

        if ($driver === 'sqlite') {
            $database = (string) config('database.connections.sqlite.database', '');
            if ($database === ':memory:' || $database === '') {
                throw new \RuntimeException('SQLite in-memory databases cannot be restored from a file backup.');
            }

            $backupDatabase = $extractDir . '/database/database.sqlite';
            if (! File::exists($backupDatabase)) {
                throw new \RuntimeException('Backup database file is missing.');
            }

            if (File::exists($database)) {
                File::copy($database, $database . '.pre-restore-' . date('YmdHis'));
            }

            // Windows keeps the SQLite file handle open through PDO; release
            // it before replacing the file, then reconnect to the new state.
            DB::disconnect();
            DB::purge();
            gc_collect_cycles();

            File::copy($backupDatabase, $database);

            DB::reconnect();

            return;
        }

        if (! in_array($driver, ['mysql', 'mariadb'], true)) {
            throw new \RuntimeException('Unsupported backup database driver: ' . (string) $driver);
        }

        $sqlPath = $extractDir . '/database/dump.sql';
        if (! File::exists($sqlPath)) {
            throw new \RuntimeException('Backup SQL dump is missing.');
        }

        if (! $this->restoreWithClient($sqlPath)) {
            $this->restoreWithPdo($sqlPath);
        }

        // The dump recreates tables on a separate connection.
        DB::purge();
        DB::reconnect();
    }

    private function restoreWithClient(string $sqlPath): bool
    {
        $connection = (array) config('database.connections.' . config('database.default'));
        $client = (string) (config('database.connections.' . config('database.default') . '.mysql_path') ?? '');
        if ($client === '' || ! File::isFile($client)) {
            $client = (string) (app(BackupPolicyService::class)->findBinary('client') ?? '');
        }
        if ($client === '' || ! File::isFile($client)) {
            return false;
        }

        $database = (string) ($connection['database'] ?? '');
        $credentialFile = tempnam(sys_get_temp_dir(), 'applymate-restore-');
        if ($credentialFile === false) {
            return false;
        }
        @chmod($credentialFile, 0600);
        $lines = [
            '[client]',
            'host=' . (string) ($connection['host'] ?? '127.0.0.1'),
            'port=' . (string) ($connection['port'] ?? 3306),
            'user=' . (string) ($connection['username'] ?? ''),
        ];
        if ((string) ($connection['password'] ?? '') !== '') {
            $lines[] = 'password=' . (string) $connection['password'];
        }
        File::put($credentialFile, implode("\n", $lines) . "\n");

        try {
            $process = proc_open([
                $client,
                '--defaults-extra-file=' . $credentialFile,
                '--default-character-set=utf8mb4',
                $database,
            ], [
                0 => ['pipe', 'r'],
                1 => ['pipe', 'w'],
                2 => ['pipe', 'w'],
            ], $pipes);

            if (! is_resource($process)) {
                return false;
            }

            $dump = fopen($sqlPath, 'rb');
            if ($dump === false) {
                fclose($pipes[0]);
                fclose($pipes[1]);
                fclose($pipes[2]);
                proc_close($process);

                return false;
            }
            stream_copy_to_stream($dump, $pipes[0]);
            fclose($dump);
            fclose($pipes[0]);
            fclose($pipes[1]);
            $stderr = stream_get_contents($pipes[2]);
            fclose($pipes[2]);
            $exitCode = proc_close($process);

            if ($exitCode !== 0) {
                throw new \RuntimeException('Database restore failed: ' . trim((string) $stderr));
            }

            return true;
        } finally {
            @unlink($credentialFile);
        }
    }

    private function restoreWithPdo(string $sqlPath): void
    {
        $pdo = DB::connection()->getPdo();
        $sql = File::get($sqlPath);

        $pdo->exec('SET FOREIGN_KEY_CHECKS=0');
        try {
            foreach ($this->splitStatements($sql) as $statement) {
                $statement = trim($statement);
                if ($statement === '') {
                    continue;
                }
                $pdo->exec($statement);
            }
        } finally {
            $pdo->exec('SET FOREIGN_KEY_CHECKS=1');
        }
    }

    /**
     * Split a SQL dump into statements without breaking quoted strings or
     * comments. Supports mysqldump DELIMITER directives.
     *
     * @return list<string>
     */
    public function splitStatements(string $sql): array
    {
        $statements = [];
        $buffer = '';
        $delimiter = ';';
        $length = strlen($sql);
        $index = 0;
        $inSingle = false;
        $inDouble = false;
        $inBacktick = false;
        $inLineComment = false;
        $inBlockComment = false;

        while ($index < $length) {
            $char = $sql[$index];

            if ($inLineComment) {
                if ($char === "\n") {
                    $inLineComment = false;
                    $buffer .= $char;
                }
                $index++;
                continue;
            }

            if ($inBlockComment) {
                if ($char === '*' && ($sql[$index + 1] ?? '') === '/') {
                    $inBlockComment = false;
                    $index += 2;
                    continue;
                }
                $index++;
                continue;
            }

            if (! $inSingle && ! $inDouble && ! $inBacktick) {
                $remaining = substr($sql, $index);
                if (preg_match('/^DELIMITER[ \t]+(\S+)[ \t]*\r?\n/i', $remaining, $match) === 1) {
                    if (trim($buffer) !== '') {
                        $statements[] = $buffer;
                        $buffer = '';
                    }
                    $delimiter = $match[1];
                    $index += strlen($match[0]);
                    continue;
                }

                if (($char === '-' && ($sql[$index + 1] ?? '') === '-' && in_array($sql[$index + 2] ?? "\n", [' ', "\t", "\r", "\n"], true)) || $char === '#') {
                    $inLineComment = true;
                    $index++;
                    continue;
                }

                if ($char === '/' && ($sql[$index + 1] ?? '') === '*') {
                    $inBlockComment = true;
                    $index += 2;
                    continue;
                }

                if (substr($sql, $index, strlen($delimiter)) === $delimiter) {
                    $statements[] = $buffer;
                    $buffer = '';
                    $index += strlen($delimiter);
                    continue;
                }
            }

            if ($char === "'" && ! $inDouble && ! $inBacktick) {
                if ($inSingle && ($sql[$index + 1] ?? '') === "'") {
                    $buffer .= "''";
                    $index += 2;
                    continue;
                }
                // Backslash escape inside single-quoted strings.
                if ($inSingle && $index > 0 && $sql[$index - 1] === '\\') {
                    $buffer .= $char;
                    $index++;
                    continue;
                }
                $inSingle = ! $inSingle;
            } elseif ($char === '"' && ! $inSingle && ! $inBacktick) {
                if ($inDouble && ($sql[$index + 1] ?? '') === '"') {
                    $buffer .= '""';
                    $index += 2;
                    continue;
                }
                if ($inDouble && $index > 0 && $sql[$index - 1] === '\\') {
                    $buffer .= $char;
                    $index++;
                    continue;
                }
                $inDouble = ! $inDouble;
            } elseif ($char === '`' && ! $inSingle && ! $inDouble) {
                $inBacktick = ! $inBacktick;
            }

            $buffer .= $char;
            $index++;
        }

        if (trim($buffer) !== '') {
            $statements[] = $buffer;
        }

        return $statements;
    }

    private function restoreFiles(string $extractDir): void
    {
        foreach (['private', 'public'] as $area) {
            $source = $extractDir . '/files/' . $area;
            if (! File::isDirectory($source)) {
                continue;
            }

            $target = storage_path('app/' . $area);
            File::ensureDirectoryExists($target);

            foreach (File::allFiles($source) as $file) {
                $relative = substr($file->getPathname(), strlen(rtrim($source, DIRECTORY_SEPARATOR)) + 1);
                $relative = str_replace(['/', '\\'], DIRECTORY_SEPARATOR, $relative);
                if (str_contains($relative, '..')) {
                    throw new \RuntimeException('Unsafe restore path.');
                }

                $destination = $target . DIRECTORY_SEPARATOR . $relative;
                File::ensureDirectoryExists(dirname($destination));
                if (File::isDirectory($destination)) {
                    throw new \RuntimeException('Restore file write failed: ' . $relative);
                }
                if (! @File::copy($file->getPathname(), $destination) || ! File::isFile($destination)) {
                    throw new \RuntimeException('Restore file write failed: ' . $relative);
                }
            }
        }
    }

    public function tableCount(): int
    {
        try {
            $driver = (string) config('database.default');
            if ($driver === 'sqlite') {
                $row = DB::selectOne("select count(*) as aggregate from sqlite_master where type = 'table' and name not like 'sqlite_%'");

                return (int) ($row->aggregate ?? 0);
            }

            $row = DB::selectOne('select count(*) as aggregate from information_schema.tables where table_schema = database()');

            return (int) ($row->aggregate ?? 0);
        } catch (\Throwable) {
            return 0;
        }
    }
}
