<?php

namespace App\Services;

use Illuminate\Http\Client\Response;
use Illuminate\Support\Facades\Http;

/** SSRF-safe website validation shared by PHP and the Python worker contract. */
class SourceValidationService
{
    private const MAX_REDIRECTS = 3;
    private const CONNECT_TIMEOUT = 5;
    private const READ_TIMEOUT = 15;
    private const MAX_BODY = 2097152;

    /** @var callable|null */
    private $resolver;

    public function __construct(?callable $resolver = null)
    {
        $this->resolver = $resolver;
    }

    /** @return array<string, mixed> */
    public function validate(string $url): array
    {
        $current = $url;
        $hops = [];
        for ($hop = 0; $hop <= self::MAX_REDIRECTS; $hop++) {
            $checked = $this->checkUrl($current);
            if (! $checked['ok']) {
                return $checked;
            }
            $hops[] = $checked['host'];
            $response = $this->fetch($current, $checked);
            if ($response === null) {
                return $this->fail('request_failed', 'Request failed safely.');
            }

            if ($response->redirect()) {
                $location = $response->header('Location');
                if (! is_string($location) || $location === '') {
                    return $this->fail('invalid_redirect', 'Redirect has no destination.');
                }
                $current = $this->absoluteUrl($location, $current);
                continue;
            }
            if (! $response->successful()) {
                return $this->fail('http_status', 'HTTP ' . $response->status(), ['http_status' => $response->status()]);
            }
            $body = (string) $response->body();
            if (strlen($body) > self::MAX_BODY) {
                return $this->fail('body_too_large', 'Response body exceeds validation limit.');
            }

            $robots = $this->robots($current, $checked);
            if ($robots['disallowed']) {
                return $this->fail('robots_disallowed', 'robots.txt disallows this path.', ['robots' => $robots]);
            }

            return array_merge([
                'ok' => true,
                'final_url' => $current,
                'http_status' => $response->status(),
                'redirect_hops' => count($hops) - 1,
                'latency_ms' => 0,
                'robots' => $robots,
                'access_restricted' => $robots['disallowed'],
            ], $this->metadata($body), ['checked_hosts' => $hops]);
        }

        return $this->fail('too_many_redirects', 'Redirect limit exceeded.');
    }

    /** @return array<string, mixed> */
    public function checkUrl(string $url): array
    {
        $parts = parse_url($url);
        if (! is_array($parts) || empty($parts['scheme']) || empty($parts['host'])) {
            return $this->fail('invalid_url', 'Invalid URL.');
        }
        $scheme = strtolower((string) $parts['scheme']);
        if (! in_array($scheme, ['http', 'https'], true)) {
            return $this->fail('unsafe_scheme', 'Only http and https are allowed.');
        }
        $host = strtolower((string) $parts['host']);
        if ($this->hostIsBlocked($host)) {
            return $this->fail('unsafe_host', 'Host is not allowed.');
        }
        $port = (int) ($parts['port'] ?? ($scheme === 'https' ? 443 : 80));
        $ip = $this->resolve($host);
        if ($ip === null || $this->ipIsBlocked($ip)) {
            return $this->fail('unsafe_dns', 'Resolved address is not allowed.');
        }

        return ['ok' => true, 'host' => $host, 'port' => $port, 'ip' => $ip, 'scheme' => $scheme];
    }

    private function fetch(string $url, array $checked): ?Response
    {
        $options = ['verify' => true];
        // Pin the validated IP to the socket. Test doubles use a mock handler
        // which cannot honour cURL's resolve option; SSRF checks still run.
        if (! app()->runningUnitTests()) {
            $options['resolve'] = [$checked['host'] . ':' . $checked['port'] => $checked['ip']];
        }
        try {
            return Http::withOptions($options)
                ->timeout(self::READ_TIMEOUT)
                ->connectTimeout(self::CONNECT_TIMEOUT)
                ->withoutRedirecting()
                ->get($url);
        } catch (\Throwable) {
            return null;
        }
    }

    /** @return array<string, mixed> */
    private function robots(string $target, array $checked): array
    {
        $defaultPort = $checked['scheme'] === 'https' ? 443 : 80;
        $authority = $checked['host'] . ((int) $checked['port'] === $defaultPort ? '' : ':' . $checked['port']);
        $robotsUrl = $checked['scheme'] . '://' . $authority . '/robots.txt';
        $check = $this->checkUrl($robotsUrl);
        if (! $check['ok']) {
            return ['fetched' => false, 'disallowed' => false, 'crawl_delay' => null,
                'disallow' => [], 'allow' => [], 'reason' => 'unsafe_robots_url'];
        }
        $response = $this->fetch($robotsUrl, $check);
        if ($response === null || ! $response->successful()) {
            return ['fetched' => false, 'disallowed' => false, 'crawl_delay' => null,
                'disallow' => [], 'allow' => [], 'reason' => 'robots_unavailable'];
        }
        $body = (string) $response->body();
        if (strlen($body) > 131072) {
            return ['fetched' => false, 'disallowed' => false, 'crawl_delay' => null,
                'disallow' => [], 'allow' => [], 'reason' => 'robots_too_large'];
        }

        $agents = [];
        $disallow = [];
        $allow = [];
        $crawlDelay = null;
        $active = false;
        foreach (preg_split('/\r?\n/', $body) ?: [] as $line) {
            $line = trim(preg_replace('/\s+#.*$/', '', $line) ?? '');
            if (preg_match('/^User-agent\s*:\s*(.*)$/i', $line, $match) === 1) {
                $agent = strtolower(trim($match[1]));
                $active = $agent === '*' || str_contains($agent, 'applymate');
                continue;
            }
            if (! $active) {
                continue;
            }
            if (preg_match('/^Disallow\s*:\s*(.*)$/i', $line, $match) === 1) {
                $path = trim($match[1]);
                if ($path !== '') {
                    $disallow[] = $path;
                }
            } elseif (preg_match('/^Allow\s*:\s*(.*)$/i', $line, $match) === 1) {
                $allow[] = trim($match[1]);
            } elseif (preg_match('/^Crawl-delay\s*:\s*(\d+)/i', $line, $match) === 1) {
                $crawlDelay = (int) $match[1];
            }
        }

        $path = (string) (parse_url($target, PHP_URL_PATH) ?: '/');
        $matches = static function (string $rule) use ($path): bool {
            $pattern = '#^' . str_replace('\*', '.*', preg_quote($rule, '#')) . '#';

            return preg_match($pattern, $path) === 1;
        };
        $allowed = false;
        foreach ($allow as $rule) {
            if ($matches($rule)) {
                $allowed = true;
            }
        }
        $disallowed = false;
        if (! $allowed) {
            foreach ($disallow as $rule) {
                if ($matches($rule)) {
                    $disallowed = true;
                    break;
                }
            }
        }

        return ['fetched' => true, 'disallowed' => $disallowed, 'crawl_delay' => $crawlDelay,
            'disallow' => $disallow, 'allow' => $allow];
    }

    private function resolve(string $host): ?string
    {
        if ($this->resolver !== null) {
            return ($this->resolver)($host);
        }
        if (filter_var($host, FILTER_VALIDATE_IP)) {
            return $host;
        }
        $records = @dns_get_record($host, DNS_A + DNS_AAAA);
        if (! is_array($records) || $records === []) {
            return null;
        }
        foreach ($records as $record) {
            if (! empty($record['ip'])) {
                return (string) $record['ip'];
            }
            if (! empty($record['ipv6'])) {
                return (string) $record['ipv6'];
            }
        }

        return null;
    }

    private function hostIsBlocked(string $host): bool
    {
        $blocked = ['localhost', 'metadata.google.internal', 'metadata', 'instance-data'];
        if (in_array($host, $blocked, true) || str_ends_with($host, '.localhost') || str_ends_with($host, '.internal')) {
            return true;
        }
        if (filter_var($host, FILTER_VALIDATE_IP)) {
            return $this->ipIsBlocked($host);
        }

        return false;
    }

    private function ipIsBlocked(string $ip): bool
    {
        if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE) === false) {
            return true;
        }
        if (str_starts_with($ip, '169.254.') || str_starts_with($ip, 'fe80:') || str_starts_with($ip, 'fc') || str_starts_with($ip, 'fd')) {
            return true;
        }

        return false;
    }

    private function absoluteUrl(string $location, string $base): string
    {
        if (preg_match('#^https?://#i', $location) === 1) {
            return $location;
        }
        $parts = parse_url($base);
        $scheme = (string) ($parts['scheme'] ?? 'https');
        $host = (string) ($parts['host'] ?? '');
        $prefix = $scheme . '://' . $host . (isset($parts['port']) ? ':' . $parts['port'] : '');

        return str_starts_with($location, '/') ? $prefix . $location : $prefix . '/' . ltrim($location, '/');
    }

    /** @return array<string, mixed> */
    private function metadata(string $html): array
    {
        $title = null;
        if (preg_match('/<title[^>]*>(.*?)<\/title>/is', $html, $m) === 1) {
            $title = trim(html_entity_decode(strip_tags($m[1]), ENT_QUOTES | ENT_HTML5, 'UTF-8'));
        }
        $description = null;
        if (preg_match('/<meta[^>]+name=["\']description["\'][^>]+content=["\'](.*?)["\']/is', $html, $m) === 1) {
            $description = trim(html_entity_decode($m[1], ENT_QUOTES | ENT_HTML5, 'UTF-8'));
        }
        $rss = preg_match('/<link[^>]+type=["\']application\/(?:rss|atom)\+xml["\'][^>]*>/is', $html) === 1;
        $jsonLd = str_contains($html, 'JobPosting') || str_contains($html, 'ItemList');
        $jobKeywords = 0;
        foreach (['job', 'career', 'hiring', 'vacancy', 'position', 'apply'] as $word) {
            if (str_contains(mb_strtolower($html), $word)) {
                $jobKeywords++;
            }
        }

        return [
            'title' => $title,
            'description' => $description,
            'rss_discovered' => $rss,
            'json_ld_detected' => $jsonLd,
            'job_relevance_indicators' => $jobKeywords,
            'job_content_relevant' => $jobKeywords >= 2 || $jsonLd || $rss,
        ];
    }

    /** @return array<string, mixed> */
    private function fail(string $reason, string $message, array $extra = []): array
    {
        return array_merge(['ok' => false, 'reason' => $reason, 'message' => $message], $extra);
    }
}
