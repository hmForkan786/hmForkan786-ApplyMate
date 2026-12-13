<?php

namespace App\Services;

final class AppKeyFormat
{
    /** Validates the approved `base64:<43-char unpadded Base64 of 32 bytes>` form. */
    public static function valid(string $key): bool
    {
        if (! str_starts_with($key, 'base64:') || strlen($key) !== 50) {
            return false;
        }
        $encoded = substr($key, 7);
        $decoded = base64_decode($encoded, true);

        return $decoded !== false
            && strlen($decoded) === 32
            && $encoded === rtrim(base64_encode($decoded), '=');
    }
}
