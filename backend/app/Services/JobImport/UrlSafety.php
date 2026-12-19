<?php

namespace App\Services\JobImport;

use App\Services\SourceValidationService;

class UrlSafety
{
    public static function isSafe(string $url): bool
    {
        // A single authoritative SSRF check: scheme, credentials, host
        // denylist, DNS resolution and non-public IPv4/IPv6 ranges.
        $checked = app(SourceValidationService::class)->checkUrl($url);

        return (bool) ($checked['ok'] ?? false);
    }

    public static function isSafeRedirectChain(string $url, int $maxRedirects = 5): bool
    {
        if (! self::validateInitialUrl($url)) {
            return false;
        }

        $current = $url;
        $seen = [];

        for ($i = 0; $i < $maxRedirects; $i++) {
            if (isset($seen[$current])) {
                return false;
            }
            $seen[$current] = true;

            if (! self::validateInitialUrl($current)) {
                return false;
            }

            try {
                $response = \Illuminate\Support\Facades\Http::timeout(15)
                    ->withoutRedirecting()
                    ->get($current);
            } catch (\Throwable $e) {
                return false;
            }

            if (! $response->redirect()) {
                // Reachability and HTTP status are import concerns, not URL
                // safety concerns. Any completed non-redirect response means no
                // unsafe redirect was followed.
                return true;
            }

            $location = $response->header('Location');
            if (! is_string($location) || trim($location) === '') {
                return false;
            }

            $next = self::resolveUrl($current, trim($location));
            if ($next === null || isset($seen[$next])) {
                return false;
            }
            $current = $next;
        }

        return false;
    }

    public static function isSafeWithRedirects(string $url, int $maxRedirects = 5): bool
    {
        return self::isSafeRedirectChain($url, $maxRedirects);
    }

    public static function validateRedirects(string $url, int $maxRedirects = 5): bool
    {
        return self::isSafeRedirectChain($url, $maxRedirects);
    }

    private static function validateInitialUrl(string $url): bool
    {
        return self::isSafe($url);
    }

    private static function resolveUrl(string $base, string $location): ?string
    {
        if (preg_match('#^https?://#i', $location)) {
            return $location;
        }
        if (str_starts_with($location, '//')) {
            $scheme = parse_url($base, PHP_URL_SCHEME) ?: 'https';

            return $scheme.':'.$location;
        }

        $parts = parse_url($base);
        if (! is_array($parts) || empty($parts['host'])) {
            return null;
        }

        $scheme = $parts['scheme'] ?? 'https';
        $host = $parts['host'];
        $port = isset($parts['port']) ? ':'.$parts['port'] : '';

        if (str_starts_with($location, '/')) {
            return $scheme.'://'.$host.$port.$location;
        }

        $path = $parts['path'] ?? '/';
        $directory = str_contains($path, '/') ? substr($path, 0, (int) strrpos($path, '/') + 1) : '/';

        return $scheme.'://'.$host.$port.$directory.$location;
    }
}
