<?php

namespace App\Services\Email;

use App\Models\EmailAccountConnection;
use App\Models\User;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;
use RuntimeException;

/**
 * Gmail OAuth 2.0 flow limited to the read-only gmail.readonly scope.
 *
 * State is bound to the authenticated user and validated on callback. Tokens
 * are handed to the model's encrypted cast; they are never logged or returned
 * by any API response.
 */
class GmailOAuthService
{
    private const SCOPE = 'https://www.googleapis.com/auth/gmail.readonly';

    private const AUTH_URL = 'https://accounts.google.com/o/oauth2/v2/auth';

    private const TOKEN_URL = 'https://oauth2.googleapis.com/token';

    private const REVOKE_URL = 'https://oauth2.googleapis.com/revoke';

    private const STATE_TTL_SECONDS = 600;

    public function isConfigured(): bool
    {
        return $this->clientId() !== '' && $this->clientSecret() !== '' && $this->redirectUri() !== '';
    }

    public function authorizationUrl(User $user): string
    {
        if (! $this->isConfigured()) {
            throw new RuntimeException('Gmail OAuth is not configured.');
        }

        $state = bin2hex(random_bytes(32));
        Cache::put($this->stateKey($user->id), $state, now()->addSeconds(self::STATE_TTL_SECONDS));

        return self::AUTH_URL . '?' . http_build_query([
            'client_id' => $this->clientId(),
            'redirect_uri' => $this->redirectUri(),
            'response_type' => 'code',
            'scope' => self::SCOPE,
            'state' => $state,
            'access_type' => 'offline',
            'prompt' => 'consent',
        ]);
    }

    public function handleCallback(User $user, string $code, string $state): EmailAccountConnection
    {
        if ($code === '') {
            throw new RuntimeException('Missing authorization code.');
        }

        $key = $this->stateKey($user->id);
        $expected = Cache::get($key);
        Cache::forget($key); // single-use, prevents replay

        if (! is_string($expected) || ! hash_equals($expected, $state)) {
            throw new RuntimeException('Invalid OAuth state.');
        }
        if (! $this->isConfigured()) {
            throw new RuntimeException('Gmail OAuth is not configured.');
        }

        $response = Http::timeout(20)->post(self::TOKEN_URL, [
            'client_id' => $this->clientId(),
            'client_secret' => $this->clientSecret(),
            'code' => $code,
            'grant_type' => 'authorization_code',
            'redirect_uri' => $this->redirectUri(),
        ]);

        if (! $response->successful()) {
            throw new RuntimeException('OAuth token exchange failed.');
        }

        $data = $response->json() ?? [];
        if (! is_string($data['access_token'] ?? null) || $data['access_token'] === '') {
            throw new RuntimeException('OAuth response did not contain an access token.');
        }

        $tokens = [
            'access_token' => (string) $data['access_token'],
            'refresh_token' => is_string($data['refresh_token'] ?? null) ? $data['refresh_token'] : null,
            'token_type' => is_string($data['token_type'] ?? null) ? $data['token_type'] : 'Bearer',
        ];

        $expiresAt = isset($data['expires_in'])
            ? now()->addSeconds((int) $data['expires_in'])
            : null;

        $connection = EmailAccountConnection::firstOrNew([
            'user_id' => $user->id,
            'provider' => 'gmail',
        ]);
        $connection->fill([
            'status' => 'connected',
            'tokens' => $tokens,
            'scope' => self::SCOPE,
            'token_expires_at' => $expiresAt,
            'last_error' => null,
            'disconnected_at' => null,
        ]);
        $connection->save();

        return $connection;
    }

    public function ensureValidToken(EmailAccountConnection $connection): void
    {
        $tokens = $connection->tokens;
        if (! is_array($tokens) || empty($tokens['access_token'])) {
            throw new RuntimeException('Gmail connection has no usable token.');
        }

        $expiresAt = $connection->token_expires_at;
        if ($expiresAt && $expiresAt->gt(now()->addSeconds(60))) {
            return;
        }
        if (empty($tokens['refresh_token'])) {
            // A token without a refresh token may still be valid; let the API
            // decide and report a clear authorization failure if it is not.
            return;
        }

        $response = Http::timeout(20)->post(self::TOKEN_URL, [
            'client_id' => $this->clientId(),
            'client_secret' => $this->clientSecret(),
            'refresh_token' => $tokens['refresh_token'],
            'grant_type' => 'refresh_token',
        ]);

        if (! $response->successful()) {
            $connection->update(['status' => 'error', 'last_error' => 'Token refresh failed.']);
            throw new RuntimeException('Gmail token refresh failed.');
        }

        $data = $response->json() ?? [];
        $tokens['access_token'] = (string) ($data['access_token'] ?? $tokens['access_token']);
        if (! empty($data['refresh_token'])) {
            $tokens['refresh_token'] = (string) $data['refresh_token'];
        }

        $connection->update([
            'tokens' => $tokens,
            'token_expires_at' => isset($data['expires_in'])
                ? now()->addSeconds((int) $data['expires_in'])
                : null,
            'status' => 'connected',
            'last_error' => null,
        ]);
    }

    public function disconnect(EmailAccountConnection $connection): void
    {
        $tokens = $connection->tokens;
        if (is_array($tokens) && ! empty($tokens['access_token']) && $this->isConfigured()) {
            try {
                Http::timeout(10)->post(self::REVOKE_URL, [
                    'token' => $tokens['access_token'],
                    'client_id' => $this->clientId(),
                    'client_secret' => $this->clientSecret(),
                ]);
            } catch (\Throwable) {
                // Revocation failure must not block local disconnect.
            }
        }

        $connection->update([
            'status' => 'disconnected',
            'tokens' => null,
            'token_expires_at' => null,
            'last_error' => null,
            'disconnected_at' => now(),
        ]);
    }

    private function stateKey(int $userId): string
    {
        return 'gmail-oauth-state:' . $userId;
    }

    private function clientId(): string
    {
        return (string) (config('services.gmail.client_id') ?? '');
    }

    private function clientSecret(): string
    {
        return (string) (config('services.gmail.client_secret') ?? '');
    }

    private function redirectUri(): string
    {
        return (string) (config('services.gmail.redirect_uri') ?? '');
    }
}
