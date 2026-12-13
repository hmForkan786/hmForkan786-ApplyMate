<?php

namespace App\Services;

use RuntimeException;

/**
 * Fetches non-secret runtime settings and the DPAPI-protected application
 * database password over the approved APPLYRM2 local pipe.
 *
 * Security-sensitive behavior:
 * - the request uses the zero-token connection-challenge mode; SID and process
 *   identity are validated by the helper before it answers;
 * - the password exists only in memory here and in the helper's protected
 *   store: it is never logged, persisted or passed through argv/environment;
 * - the state directory is a non-secret path, resolved from an explicit
 *   non-secret override, an isolated bootstrap path file, or APPDATA.
 */
class RuntimeConfigClient
{
    private const ZERO_TOKEN = '0000000000000000000000000000000000000000000000000000000000000000';
    private const TIMEOUT_SECONDS = 5;
    private const MIN_PORT = 3307;
    private const MAX_PORT = 3317;

    /** @return array<string, mixed> */
    public function fetch(): array
    {
        $state = $this->stateDir();
        $installId = $this->installId($state);
        $pipe = '\\\\.\\pipe\\ApplyMate.RuntimeManager.AppKey.'.$installId;

        $handle = @fopen($pipe, 'r+b');
        if ($handle === false) {
            throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
        }
        stream_set_timeout($handle, self::TIMEOUT_SECONDS);

        try {
            $challengeFrame = $this->readFrame($handle);
            $challenge = $this->dataField($challengeFrame);
            if (! preg_match('/^[a-f0-9]{32}$/', $challenge)) {
                throw new RuntimeException('CHALLENGE_INVALID');
            }

            $nonce = bin2hex(random_bytes(16));
            $request = implode("\n", [
                'APPLYRM2',
                'T:'.self::ZERO_TOKEN,
                'S:'.$challenge,
                'C:runtime_config',
                'N:'.$nonce,
                'O:0',
                'L:0',
                '',
            ]);
            $this->writeFrame($handle, $request);

            $response = $this->readFrame($handle);
            if ($this->codeField($response) !== 'OK') {
                throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
            }
            $data = json_decode($this->dataField($response), true);
            if (! is_array($data)) {
                throw new RuntimeException('RUNTIME_CONFIG_INVALID');
            }

            return $this->validate($data);
        } finally {
            fclose($handle);
        }
    }

    /** @param array<string, mixed> $data
     *  @return array<string, mixed> */
    private function validate(array $data): array
    {
        $connection = $data['connection'] ?? null;
        $host = $data['host'] ?? null;
        $port = $data['port'] ?? null;
        $database = $data['database'] ?? null;
        $username = $data['username'] ?? null;
        $password = $data['password'] ?? null;

        if ($connection !== 'mysql' || $host !== '127.0.0.1'
            || ! is_int($port) || $port < self::MIN_PORT || $port > self::MAX_PORT
            || ! is_string($database) || ! preg_match('/^[A-Za-z0-9_]+$/', $database)
            || ! is_string($username) || $username === ''
            || ! is_string($password) || $password === '') {
            throw new RuntimeException('RUNTIME_CONFIG_INVALID');
        }

        // The Worker URL/token are optional in this channel's payload shape for
        // compatibility, but when present they must be loopback-only and usable.
        $workerUrl = $data['worker_url'] ?? null;
        $workerToken = $data['worker_token'] ?? null;
        // The helper omits the worker fields when the Python worker is not
        // running yet (cold start ordering: laravel precedes python-worker).
        // An empty pair means "absent", not "present but invalid".
        if ($workerUrl === '' || $workerToken === '') {
            $workerUrl = null;
            $workerToken = null;
        }
        if ($workerUrl !== null || $workerToken !== null) {
            if (! is_string($workerUrl) || ! is_string($workerToken)
                || $workerUrl === '' || $workerToken === ''
                || ! preg_match('#^http://127\.0\.0\.1:(810[0-9]|8110)/?$#', rtrim($workerUrl, '/'))
                || in_array(strtolower(trim($workerToken)), ['change-me', 'changeme', 'secret', 'token', ''], true)) {
                throw new RuntimeException('RUNTIME_CONFIG_INVALID');
            }
        }

        return [
            'connection' => $connection,
            'host' => $host,
            'port' => $port,
            'database' => $database,
            'username' => $username,
            'password' => $password,
            'charset' => is_string($data['charset'] ?? null) ? $data['charset'] : 'utf8mb4',
            'collation' => is_string($data['collation'] ?? null) ? $data['collation'] : 'utf8mb4_unicode_ci',
            'worker_url' => is_string($workerUrl) ? rtrim($workerUrl, '/') : null,
            'worker_token' => is_string($workerToken) ? $workerToken : null,
        ];
    }

    private function stateDir(): string
    {
        $override = getenv('APPLYMATE_STATE_DIR');
        if (is_string($override) && $override !== '') {
            return $override;
        }

        // Non-secret, install-local path file used by the isolated test payload.
        $pathFile = dirname(__DIR__).DIRECTORY_SEPARATOR.'bootstrap'
            .DIRECTORY_SEPARATOR.'runtime-state-path.php';
        if (is_file($pathFile)) {
            $value = require $pathFile;
            if (is_string($value) && $value !== '') {
                return $value;
            }
        }

        $appdata = getenv('APPDATA');
        if (! is_string($appdata) || $appdata === '') {
            throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
        }

        return $appdata.DIRECTORY_SEPARATOR.'ApplyMate'.DIRECTORY_SEPARATOR.'runtime-state';
    }

    private function installId(string $stateDir): string
    {
        $path = $stateDir.DIRECTORY_SEPARATOR.'install.id';
        if (! is_file($path)) {
            throw new RuntimeException('RUNTIME_CONFIG_INSTALL_MISMATCH');
        }
        $text = @file_get_contents($path);
        if (! is_string($text) || ! preg_match('/^install_id=([0-9a-f]{16})$/m', $text, $matches)) {
            throw new RuntimeException('RUNTIME_CONFIG_INSTALL_MISMATCH');
        }

        return $matches[1];
    }

    private function writeFrame($handle, string $payload): void
    {
        $frame = pack('V', strlen($payload)).$payload;
        $written = 0;
        while ($written < strlen($frame)) {
            $count = @fwrite($handle, substr($frame, $written));
            if ($count === false || $count === 0) {
                throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
            }
            $written += $count;
        }
        fflush($handle);
    }

    private function readFrame($handle): string
    {
        $header = $this->readExact($handle, 4);
        $length = unpack('V', $header)[1];
        if ($length < 12 || $length > 4096) {
            throw new RuntimeException('RUNTIME_CONFIG_INVALID');
        }

        return $this->readExact($handle, $length);
    }

    private function readExact($handle, int $length): string
    {
        $data = '';
        // A named-pipe fread can return an empty string without marking the
        // stream as timed out (notably on Windows). Without a bounded deadline
        // this loop spins until PHP's max_execution_time kills the request,
        // which surfaces as an opaque readiness timeout. Always fail closed
        // with a fixed, log-safe code instead.
        $deadline = microtime(true) + self::TIMEOUT_SECONDS;
        while (strlen($data) < $length) {
            if (microtime(true) >= $deadline) {
                throw new RuntimeException('RUNTIME_CONFIG_TIMEOUT');
            }
            $chunk = @fread($handle, $length - strlen($data));
            if ($chunk === false) {
                throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
            }
            if ($chunk === '') {
                if (! empty(stream_get_meta_data($handle)['timed_out'])) {
                    throw new RuntimeException('RUNTIME_CONFIG_TIMEOUT');
                }
                // A genuine EOF means a truncated response; keep the original
                // fixed failure code. A named pipe that is merely not ready
                // yet has no EOF and is retried until the bounded deadline.
                if (feof($handle)) {
                    throw new RuntimeException('RUNTIME_CONFIG_UNAVAILABLE');
                }
                usleep(10_000);
                continue;
            }
            $data .= $chunk;
        }

        return $data;
    }

    private function codeField(string $frame): string
    {
        foreach (explode("\n", trim($frame)) as $line) {
            if (str_starts_with($line, 'C:')) {
                return substr($line, 2);
            }
        }

        return 'RUNTIME_CONFIG_INVALID';
    }

    private function dataField(string $frame): string
    {
        foreach (explode("\n", rtrim($frame, "\n")) as $line) {
            if (str_starts_with($line, 'D:')) {
                return substr($line, 2);
            }
        }

        return '';
    }
}
