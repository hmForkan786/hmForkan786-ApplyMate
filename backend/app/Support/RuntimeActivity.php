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
            'data' => ['state' => 'unknown', 'requests' => [], 'leases' => [], 'commands' => []],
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
        if (! is_string($raw)) {
            flock($handle, LOCK_UN);
            fclose($handle);
            return self::unavailable();
        }
        if (trim($raw) === '') {
            $data = ['state' => self::STATE_ACCEPTING, 'requests' => [], 'leases' => [], 'commands' => []];
        } else {
            $data = json_decode($raw, true);
            if (! is_array($data) || ! isset($data['state'], $data['requests'], $data['leases'])) {
                // Malformed or partial state is never interpreted as zero
                // activity; fail closed instead.
                flock($handle, LOCK_UN);
                fclose($handle);
                return self::unavailable();
            }
        }
        return ['handle' => $handle, 'unavailable' => false, 'data' => $data];
    }

    private static function writeLocked(array $locked, array $data): array
    {
        $handle = $locked['handle'] ?? null;
        $path = self::path();
        if ($handle === null) {
            // A read failure has already made the activity state unavailable;
            // do not convert that into a counted request or an exception here.
            return $data;
        }

        $encoded = json_encode($data);
        if (! is_string($encoded)) {
            flock($handle, LOCK_UN);
            fclose($handle);
            throw new \RuntimeException('runtime_activity_encode_failed');
        }

        // Atomic replacement: write to a temporary file in the same directory,
        // then rename it over the activity file. A failed write never truncates
        // the previous trusted state.
        $directory = dirname($path);
        if (! is_dir($directory) && ! @mkdir($directory, 0775, true) && ! is_dir($directory)) {
            flock($handle, LOCK_UN);
            fclose($handle);
            throw new \RuntimeException('runtime_activity_unavailable');
        }

        $temporary = tempnam($directory, 'runtime-activity-');
        if ($temporary === false) {
            flock($handle, LOCK_UN);
            fclose($handle);
            throw new \RuntimeException('runtime_activity_unavailable');
        }

        $bytes = @file_put_contents($temporary, $encoded, LOCK_EX);
        if ($bytes === false) {
            @unlink($temporary);
            flock($handle, LOCK_UN);
            fclose($handle);
            throw new \RuntimeException('runtime_activity_write_failed');
        }

        flock($handle, LOCK_UN);
        fclose($handle);

        // Windows can recreate the target between unlink and rename. Rename is
        // preferred for atomicity; a bounded retry plus verified copy fallback
        // keeps the state file consistent without ever truncating it.
        $replaced = false;
        for ($attempt = 0; $attempt < 5; $attempt++) {
            if (file_exists($path)) {
                @unlink($path);
            }
            if (@rename($temporary, $path)) {
                $replaced = true;
                break;
            }
            usleep(10000);
        }
        if (! $replaced && @copy($temporary, $path)) {
            $replaced = hash_file('sha256', $temporary) === hash_file('sha256', $path);
        }
        if (! $replaced) {
            @unlink($temporary);
            throw new \RuntimeException('runtime_activity_replace_failed');
        }
        @unlink($temporary);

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
        if (count($data['requests']) !== 0
            || self::hasLiveLeases($data)
            || self::hasLiveCommands($data)) {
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

    /** Records one managed command generation as active. */
    public static function beginCommand(string $kind, string $id): array
    {
        if (! in_array($kind, ['queue', 'scheduler'], true) || $id === '') {
            throw new \InvalidArgumentException('invalid_command_activity');
        }
        $locked = self::readLocked();
        $data = $locked['data'];
        $data['commands'][$id] = [
            'kind' => $kind,
            'expires_at' => time() + (int) config('runtime.command_activity_ttl_seconds', 30),
        ];
        return self::writeLocked($locked, $data);
    }

    /** Extends one managed command lease; a missing lease is never created here. */
    public static function heartbeatCommand(string $id): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        if (isset($data['commands'][$id])) {
            $data['commands'][$id]['expires_at'] = time()
                + (int) config('runtime.command_activity_ttl_seconds', 30);
        }
        return self::writeLocked($locked, $data);
    }

    public static function endCommand(string $id): array
    {
        $locked = self::readLocked();
        $data = $locked['data'];
        unset($data['commands'][$id]);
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

    private static function hasLiveCommands(array $data): bool
    {
        foreach ($data['commands'] ?? [] as $command) {
            if (($command['expires_at'] ?? 0) <= time()
                || ! in_array($command['kind'] ?? '', ['queue', 'scheduler'], true)) {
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

    /**
     * Scopes admission to one Runtime Manager start generation.
     *
     * A stop that is interrupted after Laravel accepts the exit request leaves
     * the activity file at exit_requested. That state belongs to the previous
     * start; without this reset, the next Start can never pass the SPA
     * readiness probe. The first request from a new generation atomically
     * clears the old state and stale request/lease/command evidence.
     *
     * Returns true when admission is closed for the current generation.
     */
    public static function refreshStartGeneration(): bool
    {
        $generation = (string) config('runtime.start_generation', '');
        $locked = self::readLocked();
        $data = $locked['data'];
        $stored = (string) ($data['start_generation'] ?? '');
        if ($generation !== '' && $stored !== $generation) {
            $data['start_generation'] = $generation;
            $data['state'] = self::STATE_ACCEPTING;
            $data['requests'] = [];
            $data['leases'] = [];
            $data['commands'] = [];
            $data = self::writeLocked($locked, $data);
        }
        $state = $data['state'] ?? self::STATE_ACCEPTING;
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
                'queue_in_flight' => 0,
                'scheduler_in_flight' => 0,
                'admission_open' => false,
                'unavailable' => true,
            ];
        }
        $data = $locked['data'];
        $now = time();

        // Grace-prune long-expired evidence (T-2). A dashboard killed
        // before its pagehide release completed leaves a lease that
        // expires into "unknown" forever, wedging Stop until the next
        // start generation. Within the grace window (3x the TTL after
        // expiry) the evidence stays fail-closed below; only evidence
        // expired far beyond any plausible heartbeat gap is pruned,
        // because a live dashboard/command heartbeats much more often.
        $leaseGrace = max(1, (int) config('runtime.lease_ttl_seconds', 60)) * 3;
        $commandGrace = max(1, (int) config('runtime.command_activity_ttl_seconds', 30)) * 3;
        $pruned = false;
        foreach ($data['leases'] ?? [] as $clientId => $lease) {
            if (($lease['expires_at'] ?? 0) <= $now - $leaseGrace) {
                unset($data['leases'][$clientId]);
                $pruned = true;
            }
        }
        foreach ($data['commands'] ?? [] as $commandId => $command) {
            if (($command['expires_at'] ?? 0) <= $now - $commandGrace) {
                unset($data['commands'][$commandId]);
                $pruned = true;
            }
        }
        foreach ($data['requests'] ?? [] as $requestId => $startedAt) {
            if ((int) $startedAt <= $now - $leaseGrace) {
                unset($data['requests'][$requestId]);
                $pruned = true;
            }
        }
        if ($pruned) {
            $data = self::writeLocked($locked, $data);
        }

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
        $queueInFlight = 0;
        $schedulerInFlight = 0;
        foreach ($data['commands'] ?? [] as $command) {
            if (($command['expires_at'] ?? 0) <= $now) {
                $expired = true; // stale command evidence is unknown, never idle
                continue;
            }
            if (($command['kind'] ?? '') === 'queue') {
                $queueInFlight++;
            } elseif (($command['kind'] ?? '') === 'scheduler') {
                $schedulerInFlight++;
            } else {
                $expired = true;
            }
        }
        $state = $data['state'] ?? self::STATE_ACCEPTING;
        // When pruning wrote the store, writeLocked() already released
        // and closed the handle; only unlock explicitly on the read path.
        if (! $pruned) {
            flock($locked['handle'], LOCK_UN);
            fclose($locked['handle']);
        }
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
            'queue_in_flight' => $queueInFlight,
            'scheduler_in_flight' => $schedulerInFlight,
            // Stale or unknown activity must also close admission; otherwise an
            // expired lease could leave the runtime appearing safe to stop.
            'admission_open' => $state === self::STATE_ACCEPTING && ! $expired,
        ];
    }
}
