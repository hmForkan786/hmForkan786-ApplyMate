<?php

namespace App\Services\Ai\Usage;

/** Hashes idempotency keys so raw client secrets/keys are never persisted. */
final class AiIdempotency
{
    public const MAX_KEY_LENGTH = 500;

    public static function hash(?int $userId, string $operation, string $key): string
    {
        $key = trim($key);
        if ($key === '' || mb_strlen($key) > self::MAX_KEY_LENGTH || $operation === '') {
            throw new \InvalidArgumentException('Invalid AI idempotency input.');
        }

        $appKey = (string) config('app.key');
        if ($appKey === '') {
            throw new \RuntimeException('Application key unavailable for idempotency hashing.');
        }

        return hash_hmac('sha256', ($userId ?? 'anonymous') . '|' . $operation . '|' . $key, $appKey);
    }
}
