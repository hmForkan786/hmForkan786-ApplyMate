<?php

namespace App\Console\Commands;

use App\Services\BackupService;
use Illuminate\Console\Command;

class BackupRunCommand extends Command
{
    protected $signature = 'applymate:backup:run {--encrypt : Encrypt the backup} {--password= : Backup password when encryption is enabled}';

    protected $description = 'Create a verified ApplyMate user-data backup';

    public function handle(BackupService $service): int
    {
        $password = $this->option('password');
        try {
            $result = $service->createBackup(null, [
                'encrypt' => (bool) $this->option('encrypt'),
                'password' => is_string($password) ? $password : null,
            ]);
        } catch (\Throwable $e) {
            $this->error('Backup failed: ' . $e->getMessage());

            return self::FAILURE;
        }

        $this->info('Backup created: ' . $result['backup_id']);
        $this->line('Archive: ' . $result['archive_path']);

        return self::SUCCESS;
    }
}
