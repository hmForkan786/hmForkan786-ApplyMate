<?php

namespace App\Services;

use RuntimeException;

/**
 * APPLYRM2-over-named-pipe APP_KEY client.
 *
 * Uses the approved zero-token connection-challenge local mode. No bearer
 * token, environment secret or argv secret is used, and no value is logged.
 */
final class PipeRuntimeAppKeyClient implements RuntimeAppKeyClient
{
    private const ZERO_TOKEN = '0000000000000000000000000000000000000000000000000000000000000000';
    private const TIMEOUT_SECONDS = 5;

    public function currentKey(): string
    {
        return $this->fetch(0);
    }

    public function previousKey(): ?string
    {
        try {
            return $this->fetch(1);
        } catch (RuntimeException $error) {
            if ($error->getMessage() === 'APP_KEY_PREVIOUS_MISSING') {
                return null;
            }
            throw $error;
        }
    }

    private function fetch(int $slot): string
    {
        $state = $this->stateDir();
        $installId = $this->installId($state);
        $pipe = '\\\\.\\pipe\\ApplyMate.RuntimeManager.AppKey.'.$installId;

        $handle = @fopen($pipe, 'r+b');
        if ($handle === false) {
            throw new RuntimeException('APP_KEY_UNAVAILABLE');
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
                'C:app_key',
                'N:'.$nonce,
                'O:'.$slot,
                'L:0',
                '',
            ]);
            $this->writeFrame($handle, $request);

            $response = $this->readFrame($handle);
            $code = $this->codeField($response);
            if ($code !== 'OK') {
                throw new RuntimeException($code);
            }
            $data = json_decode($this->dataField($response), true);
            if (! is_array($data) || ! is_string($data['key'] ?? null)) {
                throw new RuntimeException('APP_KEY_INVALID');
            }
            if (! $this->validKey($data['key'])) {
                throw new RuntimeException('APP_KEY_INVALID');
            }

            return $data['key'];
        } finally {
            fclose($handle);
        }
    }

    private function validKey(string $key): bool
    {
        return AppKeyFormat::valid($key);
    }

    private function stateDir(): string
    {
        // Non-secret state-directory resolution. The isolated test payload uses
        // an install-local path file; production may use the non-secret override
        // or the standard APPDATA location. No secret is read from any of them.
        $override = getenv('APPLYMATE_STATE_DIR');
        if (is_string($override) && $override !== '') {
            return $override;
        }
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
            throw new RuntimeException('APP_KEY_UNAVAILABLE');
        }

        return $appdata.DIRECTORY_SEPARATOR.'ApplyMate'.DIRECTORY_SEPARATOR.'runtime-state';
    }

    private function installId(string $stateDir): string
    {
        $path = $stateDir.DIRECTORY_SEPARATOR.'install.id';
        if (! is_file($path)) {
            throw new RuntimeException('APP_KEY_INSTALL_MISMATCH');
        }
        $text = @file_get_contents($path);
        if (! is_string($text) || ! preg_match('/^install_id=([0-9a-f]{16})$/m', $text, $matches)) {
            throw new RuntimeException('APP_KEY_INSTALL_MISMATCH');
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
                throw new RuntimeException('APP_KEY_UNAVAILABLE');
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
            throw new RuntimeException('APP_KEY_INVALID');
        }

        return $this->readExact($handle, $length);
    }

    private function readExact($handle, int $length): string
    {
        $data = '';
        while (strlen($data) < $length) {
            $chunk = @fread($handle, $length - strlen($data));
            if ($chunk === false || $chunk === '') {
                throw new RuntimeException('APP_KEY_UNAVAILABLE');
            }
            $data .= $chunk;
        }

        return $data;
    }

    private function codeField(string $frame): string
    {
        $lines = explode("\n", trim($frame));
        foreach ($lines as $line) {
            if (str_starts_with($line, 'C:')) {
                return substr($line, 2);
            }
        }

        return 'APP_KEY_INVALID';
    }

    private function dataField(string $frame): string
    {
        $lines = explode("\n", rtrim($frame, "\n"));
        foreach ($lines as $line) {
            if (str_starts_with($line, 'D:')) {
                return substr($line, 2);
            }
        }

        return '';
    }
}
