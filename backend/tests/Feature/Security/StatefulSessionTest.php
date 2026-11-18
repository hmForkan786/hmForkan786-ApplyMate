<?php

namespace Tests\Feature\Security;

use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Laravel\Sanctum\Http\Middleware\EnsureFrontendRequestsAreStateful;
use Laravel\Sanctum\Sanctum;
use Symfony\Component\HttpFoundation\Request as SymfonyRequest;

class StatefulSessionTest extends SecurityTestCase
{
    use RefreshDatabase;

    private const PORT = 54321;

    private const ORIGIN = 'http://127.0.0.1:54321';

    public function test_stateful_domains_include_the_current_request_host_placeholder(): void
    {
        $this->assertContains(
            Sanctum::$currentRequestHostPlaceholder,
            config('sanctum.stateful'),
            true,
        );
    }

    public function test_from_frontend_resolves_the_placeholder_to_the_actual_host_and_port(): void
    {
        $url = $this->hostUrl('127.0.0.1:'.self::PORT, '/api/v1/auth/me');

        $samePort = SymfonyRequest::create($url, 'GET', [], [], [], [
            'HTTP_REFERER' => self::ORIGIN.'/',
        ]);
        $this->assertTrue(EnsureFrontendRequestsAreStateful::fromFrontend($samePort));

        $otherPort = SymfonyRequest::create($url, 'GET', [], [], [], [
            'HTTP_REFERER' => 'http://127.0.0.1:54322/',
        ]);
        $this->assertFalse(EnsureFrontendRequestsAreStateful::fromFrontend($otherPort));

        $foreignOrigin = SymfonyRequest::create($url, 'GET', [], [], [], [
            'HTTP_REFERER' => 'http://evil.example.com/',
        ]);
        $this->assertFalse(EnsureFrontendRequestsAreStateful::fromFrontend($foreignOrigin));
    }

    public function test_session_auth_works_on_a_dynamically_allocated_loopback_port(): void
    {
        $user = User::factory()->create(['email' => 'agent@example.com']);

        $headers = $this->spaHeaders(self::ORIGIN);

        $this->withCredentials();

        $login = $this->postJson(
            $this->hostUrl('127.0.0.1:'.self::PORT, '/api/v1/auth/login'),
            ['email' => 'agent@example.com', 'password' => 'password'],
            $headers,
        );

        $login->assertOk()
            ->assertJsonPath('user.email', 'agent@example.com');

        $cookies = $this->cookieFor($login);
        $this->assertArrayHasKey(
            (string) config('session.cookie'),
            $cookies,
            'A stateful login must start a session and return its cookie.',
        );

        $this->forgetGuards();

        $this->withCookies($cookies)
            ->getJson($this->hostUrl('127.0.0.1:'.self::PORT, '/api/v1/auth/me'), $headers)
            ->assertOk()
            ->assertJsonPath('user.id', $user->id)
            ->assertJsonPath('user.email', 'agent@example.com');

        $this->forgetGuards();

        $this->postJson(
            $this->hostUrl('127.0.0.1:'.self::PORT, '/api/v1/auth/logout'),
            [],
            $headers,
        )->assertOk()->assertJsonPath('message', 'Logged out.');

        $this->forgetGuards();

        $this->getJson($this->hostUrl('127.0.0.1:'.self::PORT, '/api/v1/auth/me'), $headers)
            ->assertUnauthorized();
    }

    public function test_non_stateful_origins_do_not_receive_a_session(): void
    {
        User::factory()->create(['email' => 'agent@example.com']);

        $headers = $this->spaHeaders('http://untrusted.example.org');

        $response = $this->postJson(
            $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/login'),
            ['email' => 'agent@example.com', 'password' => 'password'],
            $headers,
        );

        // A foreign Referer/Origin never becomes stateful, so no session is
        // started. The controller answers deliberately instead of failing on a
        // missing session store, and issues no session cookie.
        $response->assertUnauthorized()
            ->assertJsonPath('message', 'Authentication requires a same-origin browser session.');

        $this->assertNull($response->getCookie((string) config('session.cookie')));

        // Without a session cookie the authentication cannot be replayed.
        $this->forgetSessionState();

        $this->getJson($this->hostUrl('127.0.0.1:8088', '/api/v1/auth/me'), $headers)
            ->assertUnauthorized();
    }

    public function test_non_stateful_logout_returns_json_unauthorized(): void
    {
        // The route is also behind auth:sanctum, so the authentication
        // middleware answers before the controller guard is reached.
        $this->postJson(
            $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/logout'),
            [],
            $this->spaHeaders('http://untrusted.example.org'),
        )->assertUnauthorized()
            ->assertJsonPath('message', 'Unauthenticated.');
    }

    public function test_non_stateful_register_returns_json_unauthorized(): void
    {
        $response = $this->postJson(
            $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/register'),
            [
                'name' => 'Intruder',
                'email' => 'intruder@example.com',
                'password' => 'password',
                'password_confirmation' => 'password',
            ],
            $this->spaHeaders('http://untrusted.example.org'),
        );

        $response->assertUnauthorized()
            ->assertJsonPath('message', 'Authentication requires a same-origin browser session.');

        $this->assertNull($response->getCookie((string) config('session.cookie')));
        $this->assertDatabaseMissing('users', ['email' => 'intruder@example.com']);
    }

    public function test_missing_csrf_token_returns_419(): void
    {
        // CSRF verification is skipped while the app reports "testing";
        // present a production environment so the real middleware runs.
        $this->enforceTrustedHosts();

        $this->postJson(
            $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/login'),
            ['email' => 'nobody@example.com', 'password' => 'password'],
            $this->spaHeaders('http://127.0.0.1:8088'),
        )->assertStatus(419);
    }

    public function test_login_with_a_valid_csrf_token_succeeds(): void
    {
        $this->enforceTrustedHosts();

        $user = User::factory()->create(['email' => 'token@example.com']);

        $origin = 'http://127.0.0.1:8088';
        $headers = $this->spaHeaders($origin);

        $prime = $this->getJson(
            $this->hostUrl('127.0.0.1:8088', '/sanctum/csrf-cookie'),
            $headers,
        );
        $prime->assertNoContent();

        $token = (string) session()->token();
        $this->assertNotSame('', $token);

        $this->withCredentials()
            ->withCookies($this->cookieFor($prime))
            ->postJson(
                $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/login'),
                ['email' => 'token@example.com', 'password' => 'password'],
                $headers + ['X-CSRF-TOKEN' => $token],
            )
            ->assertOk()
            ->assertJsonPath('user.id', $user->id);
    }
}
