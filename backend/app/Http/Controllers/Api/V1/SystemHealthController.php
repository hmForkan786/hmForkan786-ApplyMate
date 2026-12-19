<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use Illuminate\Http\JsonResponse;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;

/**
 * Read-only administrator diagnostics. Combines the application's own
 * checks with the launcher-written component states. Only states and
 * fixed human-readable messages are returned; no paths, credentials,
 * tokens or raw logs.
 */
class SystemHealthController extends Controller
{
    private const KNOWN_COMPONENTS = [
        'runtime_manager' => 'Runtime manager',
        'mariadb' => 'Database (MariaDB)',
        'laravel_api' => 'Application API',
        'python_worker' => 'Browser worker',
        'queue_worker' => 'Background queue',
        'scheduler' => 'Scheduler',
        'frontend' => 'Desktop interface',
    ];

    public function index(): JsonResponse
    {
        $checks = [
            [
                'key' => 'application',
                'label' => 'Application API',
                'state' => 'RUNNING',
                'message' => 'Responding',
            ],
            $this->databaseCheck(),
        ];

        $launcher = $this->launcherComponents();
        foreach ($launcher['components'] as $key => $component) {
            $checks[] = [
                'key' => $key,
                'label' => self::KNOWN_COMPONENTS[$key] ?? $key,
                'state' => $component['state'],
                'message' => $component['message'],
            ];
        }

        $states = array_column($checks, 'state');
        $overall = in_array('FAILED', $states, true) || in_array('RECOVERY_REQUIRED', $states, true)
            ? 'degraded'
            : (in_array('UNKNOWN', $states, true) ? 'unknown' : 'healthy');

        return response()->json([
            'overall' => $overall,
            'checked_at' => now()->toIso8601String(),
            'launcher_status_available' => $launcher['available'],
            'launcher_updated_at' => $launcher['updated_at'],
            'checks' => $checks,
        ]);
    }

    /** @return array{state: string, message: string} */
    private function databaseCheck(): array
    {
        try {
            DB::select('select 1');

            return ['key' => 'database', 'label' => 'Database connection', 'state' => 'RUNNING', 'message' => 'Connected'];
        } catch (\Throwable) {
            return ['key' => 'database', 'label' => 'Database connection', 'state' => 'FAILED', 'message' => 'Not reachable'];
        }
    }

    /**
     * @return array{available: bool, updated_at: ?string, components: array<string, array{state: string, message: string}>}
     */
    private function launcherComponents(): array
    {
        $dir = (string) config('runtime.state_dir', '');
        $path = $dir !== '' ? rtrim($dir, '\\/').DIRECTORY_SEPARATOR.'startup-status.json' : '';
        if ($path === '' || ! File::isFile($path)) {
            return ['available' => false, 'updated_at' => null, 'components' => []];
        }

        $data = json_decode((string) File::get($path), true);
        if (! is_array($data) || ! is_array($data['components'] ?? null)) {
            return ['available' => false, 'updated_at' => null, 'components' => []];
        }

        $components = [];
        foreach ($data['components'] as $key => $component) {
            if (! is_array($component) || ! array_key_exists($key, self::KNOWN_COMPONENTS)) {
                continue;
            }
            $components[$key] = [
                'state' => (string) ($component['state'] ?? 'UNKNOWN'),
                'message' => $this->safeMessage((string) ($component['message'] ?? '')),
            ];
        }

        $updated = isset($data['updated_at']) && is_numeric($data['updated_at'])
            ? date(DATE_ATOM, (int) $data['updated_at'])
            : null;

        return ['available' => true, 'updated_at' => $updated, 'components' => $components];
    }

    /** Keep only short, plain status text; never pass through paths or secrets. */
    private function safeMessage(string $message): string
    {
        $message = preg_replace('/[A-Za-z]:\\\\\S*/', '[path]', $message) ?? '';
        $message = preg_replace('/(?i)(password|token|secret|key)\S*\s*[=:]\s*\S+/', '[redacted]', $message) ?? '';

        return mb_substr(trim($message), 0, 160);
    }
}
