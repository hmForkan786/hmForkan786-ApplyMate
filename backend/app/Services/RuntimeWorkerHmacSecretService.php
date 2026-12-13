<?php

namespace App\Services;

use Illuminate\Support\Facades\Process;

/**
 * Resolves the per-installation WORKER_HMAC_SECRET for the offline bridge.
 *
 * The value is generated and protected by the installer lifecycle script on
 * first boot, stored as a CurrentUser DPAPI record with a current-user-only
 * DACL, and returned on stdout only. It is never written to .env, argv, logs,
 * reports or the Git working tree. Failure is fail-closed.
 */
class RuntimeWorkerHmacSecretService
{
    private static ?string $cached = null;

    public function resolve(): ?string
    {
        if (app()->environment('testing')) {
            return null;
        }
        if (self::$cached !== null) {
            return self::$cached;
        }

        $script = dirname(base_path()) . DIRECTORY_SEPARATOR . 'installer'
            . DIRECTORY_SEPARATOR . 'src' . DIRECTORY_SEPARATOR . 'lifecycle'
            . DIRECTORY_SEPARATOR . 'provision_worker_hmac_secret.ps1';
        if (! is_file($script)) {
            return null;
        }

        $stateDir = (string) (getenv('APPLYMATE_STATE_DIR') ?: '');
        if ($stateDir === '') {
            $appdata = (string) (getenv('APPDATA') ?: '');
            if ($appdata === '') {
                return null;
            }
            $stateDir = $appdata . DIRECTORY_SEPARATOR . 'ApplyMate'
                . DIRECTORY_SEPARATOR . 'runtime-state';
        }

        try {
            $result = Process::timeout(15)->run([
                'powershell.exe',
                '-NoProfile',
                '-NonInteractive',
                '-ExecutionPolicy', 'Bypass',
                '-File', $script,
                '-StateDir', $stateDir,
                '-Action', 'Ensure',
            ]);
        } catch (\Throwable) {
            return null;
        }
        if (! $result->successful()) {
            return null;
        }
        $secret = trim($result->output());
        if (preg_match('/^[A-Za-z0-9_-]{43}$/', $secret) !== 1) {
            return null;
        }
        self::$cached = $secret;

        return $secret;
    }
}
