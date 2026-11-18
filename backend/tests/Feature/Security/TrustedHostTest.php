<?php

namespace Tests\Feature\Security;

use Symfony\Component\HttpFoundation\Request as SymfonyRequest;

class TrustedHostTest extends SecurityTestCase
{
    public function test_loopback_ipv4_host_is_allowed(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('127.0.0.1:8088'))->assertOk();
    }

    public function test_localhost_host_is_allowed(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('localhost:8088'))->assertOk();
    }

    public function test_arbitrary_allocated_loopback_ports_are_allowed(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('127.0.0.1:54321'))->assertOk();
        $this->get($this->hostUrl('localhost:49152'))->assertOk();
    }

    public function test_external_host_is_rejected(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('evil.example.com'))->assertStatus(400);
    }

    public function test_host_that_merely_ends_with_a_loopback_address_is_rejected(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('127.0.0.1.evil.example.com'))->assertStatus(400);
    }

    public function test_subdomain_of_localhost_is_rejected(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('desktop.localhost'))->assertStatus(400);
    }

    public function test_lan_address_is_rejected(): void
    {
        $this->enforceTrustedHosts();

        $this->get($this->hostUrl('192.168.1.50:8000'))->assertStatus(400);
    }

    public function test_api_routes_are_also_host_validated(): void
    {
        $this->enforceTrustedHosts();

        $this->getJson($this->hostUrl('evil.example.com', '/api/v1/health'))
            ->assertStatus(400);
    }

    public function test_host_spoof_cannot_become_stateful_through_a_matching_referer(): void
    {
        $this->enforceTrustedHosts();

        $host = 'evil.example.com';

        $this->postJson($this->hostUrl($host, '/api/v1/auth/login'), [
            'email' => 'attacker@example.com',
            'password' => 'password',
        ], $this->spaHeaders('http://'.$host))->assertStatus(400);
    }

    public function test_trusted_host_list_contains_only_loopback_patterns(): void
    {
        $this->enforceTrustedHosts();

        // Trigger one request so the middleware publishes its trusted host list.
        $this->get($this->hostUrl('127.0.0.1:8088'))->assertOk();

        $hosts = SymfonyRequest::getTrustedHosts();

        $this->assertCount(2, $hosts);
        $this->assertContains('{^127\.0\.0\.1$}i', $hosts);
        $this->assertContains('{^localhost$}i', $hosts);
    }
}
