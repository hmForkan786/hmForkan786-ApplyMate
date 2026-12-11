<?php

namespace App\Support;

/**
 * Runtime-local activity state for the approved D-07 Stop flow.
 *
 * The store is a small JSON file under Laravel's own storage directory. Every
 * mutation is guarded by an exclusive file lock so multiple requests/tabs are
 * counted accurately. Leases expire only into "unknown" state; they are never
 * silently invalidated and no user session is changed.
 */
class RuntimeActivity
{
    private const STATE_ACCEPTING = 'accepting';
    private const STATE_DRAINING = 'draining';
    private const STATE_EXIT_REQUESTED = 'exit_requested';

    public static function path(): string
    {
        $configured = (string) config('runtime.activity_path', '');
        return $configured !== '' ? $configured : storage_path('app/runtime-activity.json');
    }

    /** Safe fallback used whenever the activity store cannot be read. */
    private static function unavailable(): array
    {
        return [
            'handle' => null,
            'unavailable' => true,
            'data' => ['state' => 'unknown', 'requests' => [], 'leases' => []],
        ];
    }

    private static function readLocked(): array
    {
        $path = self::path();
        $handle = @fopen($path, 'c+');
        if ($handle === false) {
            return self::unavailable();
        }
        if (! @flock($handle, LOCK_EX)) {
            fclose($handle);
            return self::unavailable();
        }
        $raw = @stream_get_contents($handle);
        $data = is_string($raw) && $raw !== '' ? json_decode($raw, true) : null;
        if (! is_array($data)) {
            $data = ['state' => self::STATE_ACCEPTING, 'requests' => [], 'leases' => []];
        }
        return ['handle' => $handle, 'unavailable' => false, 'data' => $data];
    }

    private static function writeLocked(array $locked, array $data): array
    {
        $handle = $locked['handle'] ?? null;
        if ($handle === null) {
            // Never convert a storage failure into "no activity".
            return $data;
        }
        rewind($handle);
        ftruncate($handle, 0);
        fwrite($handle, json_encode($data));
        fflush($handle);
        flock($handle, LOCK_UN);
        fclose($handle);
        return $data;
    }

    public static function beginRequest(string $id): void
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        $data['requests'][$id] = time();
        self::writeLocked($locked, $data);
    }

    public static function endRequest(string $id): void
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        unset($data['requests'][$id]);
        self::writeLocked($locked, $data);
    }

    public static function enterDrain(): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        if ($data['state'] === self::STATE_ACCEPTING) {
            $data['state'] = self::STATE_DRAINING;
        }
        return self::writeLocked($locked, $data);
    }

    public static function requestExit(): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        if (count($data['requests']) !== 0 || self::hasLiveLeases($data)) {
            return $data; // unchanged; caller rejects with 409
        }
        $data['state'] = self::STATE_EXIT_REQUESTED;
        return self::writeLocked($locked, $data);
    }

    public static function registerLease(string $clientId, string $kind): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        $data['leases'][$clientId] = [
            'kind' => $kind,
            'status' => 'active',
            'expires_at' => time() + (int) config('runtime.lease_ttl_seconds', 60),
        ];
        return self::writeLocked($locked, $data);
    }

    public static function heartbeat(string $clientId): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        if (isset($data['leases'][$clientId])) {
            $data['leases'][$clientId]['expires_at'] = time() + (int) config('runtime.lease_ttl_seconds', 60);
            $data['leases'][$clientId]['status'] = 'active';
        }
        return self::writeLocked($locked, $data);
    }

    public static function releaseLease(string $clientId): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        unset($data['leases'][$clientId]);
        return self::writeLocked($locked, $data);
    }

    /** Records a lease whose state could not be verified by the client. */
    public static function markLeaseUnknown(string $clientId): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        $data['leases'][$clientId] = [
            'kind' => $data['leases'][$clientId]['kind'] ?? 'dashboard',
            'status' => 'unknown',
            'expires_at' => time() + (int) config('runtime.lease_ttl_seconds', 60),
        ];
        return self::writeLocked($locked, $data);
    }

    private static function hasLiveLeases(array $data): bool
    {
        foreach ($data['leases'] ?? [] as $lease) {
            $status = $lease['status'] ?? 'active';
            if ($status === 'unknown' || ($lease['expires_at'] ?? 0) > time()) {
                return true;
            }
        }
        return false;
    }

    public static function isDraining(): bool
    {
        $locked = self::readLocked();
        if (! empty($locked['unavailable'])) {
            return true; // fail closed: no new work while activity is unknown
        }
        $state = $locked['data']['state'] ?? self::STATE_ACCEPTING;
        flock($locked['handle'], LOCK_UN);
        fclose($locked['handle']);
        return $state !== self::STATE_ACCEPTING;
    }

    public static function snapshot(): array
    {
        $locked = self::readLocked();
        if (! empty($locked['unavailable'])) {
            return [
                'state' => 'unknown',
                'active_requests' => 0,
                'dashboard_leases' => 0,
                'admission_open' => false,
                'unavailable' => true,
            ];
        }
        $data = $locked['data'];
        $now = time();
        $expired = false;
        $activeLeases = 0;
        foreach ($data['leases'] ?? [] as $lease) {
            $status = $lease['status'] ?? 'active';
            if ($status === 'unknown' || ($lease['expires_at'] ?? 0) <= $now) {
                $expired = true;
            } elseif ($status === 'active') {
                $activeLeases++;
            }
        }
        $state = $data['state'] ?? self::STATE_ACCEPTING;
        flock($locked['handle'], LOCK_UN);
        fclose($locked['handle']);
        $mapped = match ($state) {
            self::STATE_ACCEPTING => 'accepting',
            self::STATE_DRAINING => count($data['requests']) === 0 ? 'drained' : 'draining',
            self::STATE_EXIT_REQUESTED => 'exit_requested',
            default => 'unknown',
        };
        return [
            'state' => $expired ? 'unknown' : $mapped,
            'active_requests' => count($data['requests']),
            'dashboard_leases' => $activeLeases,
            'admission_open' => $state === self::STATE_ACCEPTING,
        ];
    }
}
