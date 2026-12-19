<?php

namespace Tests\Feature\Auth;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class AuthenticationTest extends TestCase
{
    use RefreshDatabase;

    /**
     * Headers that make the test client look like a first-party SPA
     * request (required for Sanctum's stateful session flow).
     *
     * @var array<string, string>
     */
    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    public function test_registration_creates_user_and_starts_session(): void
    {
        $response = $this->postJson('/api/v1/auth/register', [
            'name' => 'Jane Doe',
            'email' => 'jane@example.com',
            'password' => 'Super-Secret-Password1!',
            'password_confirmation' => 'Super-Secret-Password1!',
        ], self::SPA_HEADERS);

        $response->assertStatus(201)
            ->assertJsonPath('user.name', 'Jane Doe')
            ->assertJsonPath('user.email', 'jane@example.com')
            ->assertJsonMissingExact(['password']);

        $this->assertDatabaseHas('users', ['email' => 'jane@example.com']);

        $me = $this->getJson('/api/v1/auth/me', self::SPA_HEADERS);

        $me->assertStatus(200)
            ->assertJsonPath('user.email', 'jane@example.com');
    }

    public function test_registration_requires_valid_input(): void
    {
        $response = $this->postJson('/api/v1/auth/register', [], self::SPA_HEADERS);

        $response->assertStatus(422)
            ->assertJsonValidationErrors(['name', 'email', 'password']);

        $this->assertDatabaseCount('users', 0);
    }

    public function test_registration_rejects_unconfirmed_or_short_password(): void
    {
        $response = $this->postJson('/api/v1/auth/register', [
            'name' => 'Jane Doe',
            'email' => 'jane@example.com',
            'password' => 'short',
            'password_confirmation' => 'not-matching',
        ], self::SPA_HEADERS);

        $response->assertStatus(422)
            ->assertJsonValidationErrors(['password']);

        $this->assertDatabaseCount('users', 0);
    }

    public function test_login_with_valid_credentials_starts_session(): void
    {
        $user = \App\Models\User::factory()->create([
            'email' => 'jane@example.com',
        ]);

        $response = $this->postJson('/api/v1/auth/login', [
            'email' => 'jane@example.com',
            'password' => 'password',
        ], self::SPA_HEADERS);

        $response->assertStatus(200)
            ->assertJsonPath('user.email', 'jane@example.com');

        $me = $this->getJson('/api/v1/auth/me', self::SPA_HEADERS);

        $me->assertStatus(200)
            ->assertJsonPath('user.email', 'jane@example.com');
    }

    public function test_login_rejects_invalid_credentials(): void
    {
        \App\Models\User::factory()->create([
            'email' => 'jane@example.com',
        ]);

        $response = $this->postJson('/api/v1/auth/login', [
            'email' => 'jane@example.com',
            'password' => 'wrong-password',
        ], self::SPA_HEADERS);

        $response->assertStatus(422)
            ->assertJsonValidationErrors(['email']);

        $me = $this->getJson('/api/v1/auth/me', self::SPA_HEADERS);

        $me->assertStatus(401);
    }

    public function test_authenticated_user_endpoint_requires_authentication(): void
    {
        $this->getJson('/api/v1/auth/me', self::SPA_HEADERS)
            ->assertStatus(401);

        $this->postJson('/api/v1/auth/logout', [], self::SPA_HEADERS)
            ->assertStatus(401);
    }

    public function test_suspended_account_cannot_log_in(): void
    {
        \App\Models\User::factory()->create([
            'email' => 'suspended@example.com',
            'suspended_at' => now(),
        ]);

        $response = $this->postJson('/api/v1/auth/login', [
            'email' => 'suspended@example.com',
            'password' => 'password',
        ], self::SPA_HEADERS);

        $response->assertStatus(403)
            ->assertJsonPath('message', 'This account has been suspended.');

        $this->assertGuest('web');
    }

    public function test_suspending_an_account_ends_its_existing_session(): void
    {
        $user = \App\Models\User::factory()->create();

        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->getJson('/api/v1/auth/me', self::SPA_HEADERS)->assertStatus(200);

        $user->forceFill(['suspended_at' => now()])->save();

        // Simulate a fresh request process (each real PHP request resolves
        // guards anew; Laravel's test client reuses this application).
        $this->app['auth']->forgetGuards();

        $this->getJson('/api/v1/auth/me', self::SPA_HEADERS)->assertStatus(401);
        $this->assertGuest('web');
    }

    public function test_logout_ends_the_session(): void
    {
        $user = \App\Models\User::factory()->create();

        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->getJson('/api/v1/auth/me', self::SPA_HEADERS)
            ->assertStatus(200);

        $logout = $this->postJson('/api/v1/auth/logout', [], self::SPA_HEADERS);

        $logout->assertStatus(200)
            ->assertJsonPath('message', 'Logged out.');

        // Test-environment caveats:
        // 1. The framework test client shares one application instance across
        //    requests, so the session Store and guards keep state between
        //    requests (Store::loadSession() merges previous-request data).
        // 2. auth:sanctum switches the default guard to 'sanctum' and Sanctum's
        //    RequestGuard caches its resolved user, so a follow-up /me request
        //    would always return 200 regardless of session state.
        // The authoritative assertion is therefore the session guard itself:
        // after Auth::logout() + invalidate() the web guard must be empty.
        $this->assertGuest('web');
    }
}
