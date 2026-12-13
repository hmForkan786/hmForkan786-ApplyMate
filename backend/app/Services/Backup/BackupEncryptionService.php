<?php

namespace App\Services\Backup;

/**
 * Sole archive encryption handler for ApplyMate backups.
 *
 * v2 format streams the archive in bounded AES-256-GCM chunks, each with a
 * unique nonce derived from a random base nonce and a chunk counter. Argon2id
 * derives the key from the password. v1 whole-file envelopes remain readable.
 * The password is never stored.
 */
class BackupEncryptionService
{
    private const MAGIC = 'APPLYMATE-BACKUP-ENC';
    private const VERSION = 2;
    private const LEGACY_VERSION = 1;
    private const CIPHER = 'aes-256-gcm';

    public function enabled(): bool
    {
        return (bool) config('backup.encryption.enabled', false);
    }

    /** @return array<string, mixed> */
    public function encryptFile(string $plainPath, string $password): array
    {
        if ($password === '') {
            throw new \InvalidArgumentException('Backup encryption password is required.');
        }

        $chunkBytes = max(65536, (int) config('backup.encryption.chunk_bytes', 1048576));
        $salt = random_bytes(16);
        $baseNonce = random_bytes(12);
        $key = $this->deriveKey($password, $salt);
        $handle = fopen($plainPath, 'rb');
        if ($handle === false) {
            throw new \RuntimeException('Unable to read backup archive for encryption.');
        }

        $chunks = [];
        $index = 0;
        try {
            while (! feof($handle)) {
                $chunk = fread($handle, $chunkBytes);
                if ($chunk === false) {
                    throw new \RuntimeException('Failed while reading backup archive.');
                }
                if ($chunk === '' && $index > 0) {
                    break;
                }
                $nonce = substr($baseNonce, 0, 8) . pack('N', $index);
                $aad = $this->chunkAad($index);
                $tag = '';
                $ciphertext = openssl_encrypt($chunk, self::CIPHER, $key, OPENSSL_RAW_DATA, $nonce, $tag, $aad);
                if ($ciphertext === false || $tag === '') {
                    throw new \RuntimeException('Backup chunk encryption failed.');
                }
                $chunks[] = ['ct' => base64_encode($ciphertext), 'tag' => base64_encode($tag)];
                $index++;
            }
        } finally {
            fclose($handle);
        }

        return [
            'magic' => self::MAGIC,
            'version' => self::VERSION,
            'cipher' => self::CIPHER,
            'kdf' => 'argon2id',
            'memory_kb' => (int) config('backup.encryption.memory_kb', 65536),
            'time_cost' => (int) config('backup.encryption.time_cost', 3),
            'parallelism' => (int) config('backup.encryption.parallelism', 1),
            'salt' => base64_encode($salt),
            'nonce' => base64_encode($baseNonce),
            'chunk_bytes' => $chunkBytes,
            'chunk_count' => count($chunks),
            'chunks' => $chunks,
        ];
    }

    public function decryptToFile(array $envelope, string $password, string $targetPath): void
    {
        if (($envelope['magic'] ?? null) !== self::MAGIC) {
            throw new \RuntimeException('Invalid encrypted backup header.');
        }
        $version = (int) ($envelope['version'] ?? 0);
        if (! in_array($version, [self::LEGACY_VERSION, self::VERSION], true)) {
            throw new \RuntimeException('Unsupported encrypted backup version.');
        }
        if (($envelope['cipher'] ?? null) !== self::CIPHER || ($envelope['kdf'] ?? null) !== 'argon2id') {
            throw new \RuntimeException('Unsupported backup encryption parameters.');
        }
        if ($password === '') {
            throw new \InvalidArgumentException('Backup encryption password is required.');
        }

        $salt = base64_decode((string) ($envelope['salt'] ?? ''), true);
        if ($salt === false) {
            throw new \RuntimeException('Corrupt encrypted backup salt.');
        }
        $key = $this->deriveKey(
            $password,
            $salt,
            (int) ($envelope['memory_kb'] ?? 65536),
            (int) ($envelope['time_cost'] ?? 3),
        );

        if ($version === self::LEGACY_VERSION) {
            $this->decryptLegacy($envelope, $key, $targetPath);

            return;
        }

        $baseNonce = base64_decode((string) ($envelope['nonce'] ?? ''), true);
        $chunks = $envelope['chunks'] ?? null;
        if ($baseNonce === false || strlen($baseNonce) !== 12 || ! is_array($chunks)) {
            throw new \RuntimeException('Corrupt chunked encrypted backup.');
        }

        $handle = fopen($targetPath, 'wb');
        if ($handle === false) {
            throw new \RuntimeException('Unable to write decrypted backup.');
        }
        try {
            foreach ($chunks as $index => $chunk) {
                if (! is_array($chunk)) {
                    throw new \RuntimeException('Corrupt encrypted chunk.');
                }
                $ciphertext = base64_decode((string) ($chunk['ct'] ?? ''), true);
                $tag = base64_decode((string) ($chunk['tag'] ?? ''), true);
                if ($ciphertext === false || $tag === false || strlen($tag) !== 16) {
                    throw new \RuntimeException('Corrupt encrypted chunk.');
                }
                $nonce = substr($baseNonce, 0, 8) . pack('N', (int) $index);
                $plain = openssl_decrypt(
                    $ciphertext,
                    self::CIPHER,
                    $key,
                    OPENSSL_RAW_DATA,
                    $nonce,
                    $tag,
                    $this->chunkAad((int) $index),
                );
                if ($plain === false) {
                    throw new \RuntimeException('Backup decryption failed; password may be incorrect or data corrupted.');
                }
                if (fwrite($handle, $plain) === false) {
                    throw new \RuntimeException('Unable to write decrypted backup.');
                }
            }
        } finally {
            fclose($handle);
        }
    }

    public function isEncrypted(string $path): bool
    {
        $handle = fopen($path, 'rb');
        if ($handle === false) {
            return false;
        }
        $prefix = fread($handle, 48);
        fclose($handle);

        return str_contains((string) $prefix, self::MAGIC);
    }

    /** @return array<string, mixed> */
    public function metadata(): array
    {
        return [
            'status' => $this->enabled() ? 'encrypted' : 'none',
            'cipher' => $this->enabled() ? self::CIPHER : null,
            'kdf' => $this->enabled() ? 'argon2id' : null,
            'format_version' => self::VERSION,
            'recovery_warning' => 'Loss of the backup password makes an encrypted backup unrecoverable.',
        ];
    }

    private function decryptLegacy(array $envelope, string $key, string $targetPath): void
    {
        $nonce = base64_decode((string) ($envelope['nonce'] ?? ''), true);
        $tag = base64_decode((string) ($envelope['tag'] ?? ''), true);
        $ciphertext = base64_decode((string) ($envelope['ciphertext'] ?? ''), true);
        if ($nonce === false || $tag === false || $ciphertext === false) {
            throw new \RuntimeException('Corrupt encrypted backup envelope.');
        }
        $plain = openssl_decrypt(
            $ciphertext,
            self::CIPHER,
            $key,
            OPENSSL_RAW_DATA,
            $nonce,
            $tag,
            self::MAGIC . '|v' . self::LEGACY_VERSION,
        );
        if ($plain === false || file_put_contents($targetPath, $plain) === false) {
            throw new \RuntimeException('Backup decryption failed; password may be incorrect.');
        }
    }

    private function chunkAad(int $index): string
    {
        return self::MAGIC . '|v' . self::VERSION . '|chunk' . $index;
    }

    private function deriveKey(string $password, string $salt, ?int $memory = null, ?int $time = null): string
    {
        if (! function_exists('sodium_crypto_pwhash')) {
            throw new \RuntimeException('Argon2id support is unavailable.');
        }

        return sodium_crypto_pwhash(
            32,
            $password,
            $salt,
            $time ?? (int) config('backup.encryption.time_cost', 3),
            ($memory ?? (int) config('backup.encryption.memory_kb', 65536)) * 1024,
            SODIUM_CRYPTO_PWHASH_ALG_ARGON2ID13,
        );
    }
}
