<?php

namespace Tests\Feature\P6;

use App\Services\SourceValidationService;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\TestCase;

/**
 * SSRF containment for the shared URL validator: only publicly routable
 * http(s) destinations without embedded credentials may be fetched.
 */
class SourceValidationSsrfTest extends TestCase
{
    private function service(?string $resolved = '93.184.216.34'): SourceValidationService
    {
        return new SourceValidationService(
            $resolved === null ? null : fn (string $host) => $resolved,
        );
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function blockedUrls(): iterable
    {
        yield 'loopback' => ['http://127.0.0.1/'];
        yield 'loopback range' => ['http://127.10.20.30/'];
        yield 'rfc1918 10/8' => ['http://10.0.0.5/'];
        yield 'rfc1918 172.16/12' => ['http://172.20.1.1/'];
        yield 'rfc1918 192.168/16' => ['http://192.168.1.1/'];
        yield 'cgnat / tailscale' => ['http://100.64.0.1/'];
        yield 'cloud metadata' => ['http://169.254.169.254/latest/meta-data/'];
        yield 'benchmark' => ['http://198.18.0.1/'];
        yield 'documentation v4' => ['http://203.0.113.5/'];
        yield 'multicast' => ['http://224.0.0.1/'];
        yield 'ipv4 mapped ipv6' => ['http://[::ffff:127.0.0.1]/'];
        yield 'ipv6 loopback' => ['http://[::1]/'];
        yield 'ipv6 unique local' => ['http://[fd00::1]/'];
        yield 'ipv6 link local' => ['http://[fe80::1]/'];
        yield 'ipv6 documentation' => ['http://[2001:db8::1]/'];
        yield 'localhost name' => ['http://localhost/'];
        yield 'internal suffix' => ['http://metadata.google.internal/'];
        yield 'credentials' => ['http://user:pass@example.com/'];
        yield 'ftp scheme' => ['ftp://example.com/'];
        yield 'file scheme' => ['file:///etc/passwd'];
        yield 'gopher scheme' => ['gopher://example.com/'];
        yield 'no host' => ['http:///jobs'];
    }

    #[DataProvider('blockedUrls')]
    public function test_non_public_destinations_are_rejected(string $url): void
    {
        $this->assertFalse($this->service()->checkUrl($url)['ok'], $url);
    }

    public function test_domain_resolving_to_private_address_is_rejected(): void
    {
        $result = $this->service('10.1.2.3')->checkUrl('https://jobs.example.com/');

        $this->assertFalse($result['ok']);
        $this->assertSame('unsafe_dns', $result['reason']);
    }

    public function test_domain_resolving_to_public_address_is_allowed(): void
    {
        $result = $this->service('93.184.216.34')->checkUrl('https://jobs.example.com/feed.xml');

        $this->assertTrue($result['ok']);
        $this->assertSame('jobs.example.com', $result['host']);
        $this->assertSame('93.184.216.34', $result['ip']);
        $this->assertSame('https', $result['scheme']);
        $this->assertSame(443, $result['port']);
    }

    public function test_url_safety_helper_delegates_to_the_shared_validator(): void
    {
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://100.64.0.1/feed'));
        $this->assertTrue(\App\Services\JobImport\UrlSafety::isSafe('https://example.com/feed'));
    }
}
