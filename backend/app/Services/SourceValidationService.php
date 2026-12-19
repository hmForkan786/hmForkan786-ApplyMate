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

    /**
     * Non-public IPv4 ranges. This is intentionally broader than RFC1918:
     * CGNAT/Tailscale, link-local metadata, documentation and benchmark nets
     * must never be reachable through server-side fetches.
     */
    private const BLOCKED_IPV4 = [
        '0.0.0.0/8',
        '10.0.0.0/8',
        '100.64.0.0/10',
        '127.0.0.0/8',
        '169.254.0.0/16',
        '172.16.0.0/12',
        '192.0.0.0/24',
        '192.0.2.0/24',
        '192.88.99.0/24',
        '192.168.0.0/16',
        '198.18.0.0/15',
        '198.51.100.0/24',
        '203.0.113.0/24',
        '224.0.0.0/4',
        '240.0.0.0/4',
    ];

    private const BLOCKED_IPV6 = [
        '64:ff9b::/96',
        '64:ff9b:1::/48',
        '100::/64',
        '2001::/32',
        '2001:2::/48',
        '2001:10::/28',
        '2001:20::/28',
        '2001:db8::/32',
        '2002::/16',
        '3fff::/20',
        'fc00::/7',
        'fe80::/10',
        'ff00::/8',
    ];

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

    /**
     * Fetch a page body through the same SSRF-safe checks as validate(),
     * without the robots.txt gate (a single user-initiated page fetch is
     * equivalent to the user opening the link in a browser).
     *
     * @return array<string, mixed> {ok, final_url, http_status, html} or a fail array
     */
    public function fetchHtml(string $url): array
    {
        $current = $url;
        for ($hop = 0; $hop <= self::MAX_REDIRECTS; $hop++) {
            $checked = $this->checkUrl($current);
            if (! $checked['ok']) {
                return $checked;
            }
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
                return $this->fail('body_too_large', 'Response body exceeds limit.');
            }

            return ['ok' => true, 'final_url' => $current, 'http_status' => $response->status(), 'html' => $body];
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
        if (array_key_exists('user', $parts) || array_key_exists('pass', $parts)) {
            return $this->fail('unsafe_credentials', 'URL credentials are not allowed.');
        }
        $scheme = strtolower((string) $parts['scheme']);
        if (! in_array($scheme, ['http', 'https'], true)) {
            return $this->fail('unsafe_scheme', 'Only http and https are allowed.');
        }
        $host = strtolower(trim((string) $parts['host']));
        if (str_starts_with($host, '[') && str_ends_with($host, ']')) {
            $host = substr($host, 1, -1);
        }
        $host = rtrim($host, '.');
        if ($host === '' || $this->hostIsBlocked($host)) {
            return $this->fail('unsafe_host', 'Host is not allowed.');
        }
        $port = (int) ($parts['port'] ?? ($scheme === 'https' ? 443 : 80));
        $ip = $this->resolve($host);
        if ($ip === null || $this->ipIsBlocked($ip)) {
            return $this->fail('unsafe_dns', 'Resolved address is not allowed.');
        }

        return ['ok' => true, 'host' => $host, 'port' => $port, 'ip' => $ip, 'scheme' => $scheme];
    }

    /**
     * Fetch a response through the same SSRF-safe, IP-pinned path used by
     * validate()/fetchHtml(). Callers that need raw status/body (for example
     * feed/API adapters) should use this instead of calling Http directly, so
     * the DNS answer that was checked is also the address that is connected to.
     *
     * @return array<string, mixed> {ok, response} or a fail array
     */
    public function fetchPinned(string $url): array
    {
        $checked = $this->checkUrl($url);
        if (! $checked['ok']) {
            return $checked;
        }

        $response = $this->fetch($url, $checked);
        if ($response === null) {
            return $this->fail('request_failed', 'Request failed safely.');
        }

        // Adapters parse this body; refuse an oversized response before it
        // reaches XML/JSON parsing even though the HTTP client buffered it.
        if (strlen((string) $response->body()) > self::MAX_BODY) {
            return $this->fail('body_too_large', 'Response body exceeds the fetch limit.');
        }

        return ['ok' => true, 'response' => $response];
    }

    private function fetch(string $url, array $checked): ?Response
    {
        $options = ['verify' => true];
        // Pin the validated IP to the socket. Test doubles use a mock handler
        // which cannot honour cURL's resolve option; SSRF checks still run.
        // Literal IP hosts need no DNS pin and IPv6 resolve entries must be
        // bracketed for cURL.
        if (! app()->runningUnitTests() && ! filter_var($checked['host'], FILTER_VALIDATE_IP)) {
            $address = str_contains((string) $checked['ip'], ':')
                ? '[' . $checked['ip'] . ']'
                : $checked['ip'];
            $options['resolve'] = [$checked['host'] . ':' . $checked['port'] => $address];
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
        $authorityHost = filter_var($checked['host'], FILTER_VALIDATE_IP, FILTER_FLAG_IPV6)
            ? '[' . $checked['host'] . ']'
            : $checked['host'];
        $authority = $authorityHost . ((int) $checked['port'] === $defaultPort ? '' : ':' . $checked['port']);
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
        $packed = @inet_pton($ip);
        if ($packed === false) {
            return true;
        }

        if (strlen($packed) === 16) {
            // IPv4-mapped IPv6 (::ffff:a.b.c.d) must be judged as IPv4.
            if (substr($packed, 0, 10) === str_repeat("\0", 10)
                && substr($packed, 10, 2) === "\xff\xff") {
                $mapped = inet_ntop(substr($packed, 12));

                return $mapped === false || $this->ipv4IsBlocked($mapped);
            }

            // Deprecated IPv4-compatible IPv6 (::/96), including :: and ::1.
            if (substr($packed, 0, 12) === str_repeat("\0", 12)) {
                return true;
            }

            foreach (self::BLOCKED_IPV6 as $cidr) {
                if ($this->cidrContains($packed, $cidr)) {
                    return true;
                }
            }

            return false;
        }

        return $this->ipv4IsBlocked($ip);
    }

    private function ipv4IsBlocked(string $ip): bool
    {
        $packed = @inet_pton($ip);
        if ($packed === false || strlen($packed) !== 4) {
            return true;
        }

        foreach (self::BLOCKED_IPV4 as $cidr) {
            if ($this->cidrContains($packed, $cidr)) {
                return true;
            }
        }

        return false;
    }

    private function cidrContains(string $packed, string $cidr): bool
    {
        [$network, $bits] = array_pad(explode('/', $cidr, 2), 2, null);
        $netPacked = @inet_pton((string) $network);
        if ($netPacked === false || strlen($netPacked) !== strlen($packed)) {
            return false;
        }

        $bits = (int) $bits;
        $maxBits = strlen($packed) * 8;
        if ($bits < 0 || $bits > $maxBits) {
            return false;
        }

        $wholeBytes = intdiv($bits, 8);
        if ($wholeBytes > 0 && substr($packed, 0, $wholeBytes) !== substr($netPacked, 0, $wholeBytes)) {
            return false;
        }

        $remaining = $bits % 8;
        if ($remaining === 0) {
            return true;
        }

        $mask = (0xFF << (8 - $remaining)) & 0xFF;

        return (ord($packed[$wholeBytes]) & $mask) === (ord($netPacked[$wholeBytes]) & $mask);
    }

    private function absoluteUrl(string $location, string $base): string
    {
        if (preg_match('#^https?://#i', $location) === 1) {
            return $location;
        }
        $parts = parse_url($base);
        $scheme = (string) ($parts['scheme'] ?? 'https');
        $host = (string) ($parts['host'] ?? '');
        $host = filter_var($host, FILTER_VALIDATE_IP, FILTER_FLAG_IPV6) ? '[' . $host . ']' : $host;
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
