<?php

namespace App\Services\JobImport;

class UrlSafety
{
    public static function isSafe(string $url): bool
    {
        return self::validateInitialUrl($url);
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
        if (! filter_var($url, FILTER_VALIDATE_URL)) {
            return false;
        }

        $scheme = parse_url($url, PHP_URL_SCHEME);
        if (! in_array($scheme, ['http', 'https'], true)) {
            return false;
        }

        $host = parse_url($url, PHP_URL_HOST);
        if (! $host) {
            return false;
        }

        if (in_array(strtolower($host), ['localhost', '127.0.0.1', '::1'], true)) {
            return false;
        }

        $ip = gethostbyname($host);
        if ($ip === $host) {
            return false;
        }
        if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE) === false) {
            return false;
        }

        return true;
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
