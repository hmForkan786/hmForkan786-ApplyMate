<?php

namespace App\Services\Backup;

use Illuminate\Support\Facades\File;

/** Configuration, capacity and binary-discovery policy for backups. */
class BackupPolicyService
{
    public function destination(): string
    {
        return (string) config('backup.destination', storage_path('app/backups'));
    }

    public function maxArchiveBytes(): int
    {
        return max(1, (int) config('backup.max_archive_bytes', 2147483648));
    }

    public function retentionEnabled(): bool
    {
        return (bool) config('backup.retention.enabled', false);
    }

    public function retentionDays(): int
    {
        return max(1, (int) config('backup.retention.keep_days', 30));
    }

    public function scheduleEnabled(): bool
    {
        return (bool) config('backup.schedule.enabled', false);
    }

    /** @return array{ok:bool,free_bytes:int,required_bytes:int,error:?string} */
    public function checkCapacity(?string $directory = null, ?int $required = null): array
    {
        $target = $directory ?: $this->destination();
        File::ensureDirectoryExists($target);
        $free = @disk_free_space($target);
        $required = $required ?: $this->maxArchiveBytes();

        if ($free === false) {
            return ['ok' => false, 'free_bytes' => 0, 'required_bytes' => $required, 'error' => 'disk_space_unavailable'];
        }
        if ((int) $free < $required) {
            return ['ok' => false, 'free_bytes' => (int) $free, 'required_bytes' => $required, 'error' => 'insufficient_disk_space'];
        }

        return ['ok' => true, 'free_bytes' => (int) $free, 'required_bytes' => $required, 'error' => null];
    }

    /** Resolve a database client binary without relying on global PATH. */
    public function findBinary(string $kind): ?string
    {
        $names = $kind === 'dump'
            ? (array) config('backup.binaries.mariadb_dump_names', [])
            : (array) config('backup.binaries.mariadb_client_names', []);

        foreach ($this->candidateDirectories() as $directory) {
            foreach ($names as $name) {
                $candidate = rtrim($directory, DIRECTORY_SEPARATOR) . DIRECTORY_SEPARATOR . $name;
                if (File::exists($candidate) && is_executable($candidate)) {
                    return $candidate;
                }
            }
        }

        return null;
    }

    /** @return list<string> */
    private function candidateDirectories(): array
    {
        $dirs = [];
        $installRoot = (string) (config('backup.binaries.install_root') ?? '');
        if ($installRoot !== '') {
            $dirs[] = rtrim($installRoot, DIRECTORY_SEPARATOR) . '/runtime/mariadb/bin';
        }
        // Packaged layout: <install>/app/backend is the Laravel base path, so
        // the bundled MariaDB client tools live two levels above it. This
        // keeps discovery working even when APPLYMATE_INSTALL_ROOT is unset.
        $derivedRoot = dirname(base_path(), 2);
        if ($derivedRoot !== '' && $derivedRoot !== DIRECTORY_SEPARATOR) {
            $dirs[] = rtrim($derivedRoot, DIRECTORY_SEPARATOR) . '/runtime/mariadb/bin';
        }
        foreach ((array) config('backup.binaries.extra_dump_dirs', []) as $extra) {
            if (is_string($extra) && $extra !== '') {
                $dirs[] = $extra;
            }
        }
        $appData = getenv('APPDATA');
        if (is_string($appData) && $appData !== '') {
            $dirs[] = $appData . '/ApplyMate/runtime/mariadb/bin';
        }

        return array_values(array_unique($dirs));
    }
}
