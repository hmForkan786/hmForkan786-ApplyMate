<?php

namespace App\Services;

use App\Models\AiSetting;
use App\Models\Profile;
use App\Models\User;

/** Explicit opt-in gate before any profile/job content reaches an AI provider. */
class AiConsentService
{
    /** @return array<string, mixed> */
    public function state(User $user): array
    {
        $consent = \App\Models\Profile::where('user_id', $user->id)->first()?->ai_consent ?? [];

        return [
            'enabled' => (bool) ($consent['enabled'] ?? false),
            'provider' => (string) ($consent['provider'] ?? ''),
            'scope' => array_values((array) ($consent['scope'] ?? [])),
            'consented_at' => $consent['consented_at'] ?? null,
        ];
    }

    /** @param list<string> $scope */
    public function grant(User $user, string $provider, array $scope): Profile
    {
        $profile = Profile::firstOrCreate(['user_id' => $user->id]);
        $profile->ai_consent = [
            'enabled' => true,
            'provider' => $provider,
            'scope' => array_values(array_unique($scope)),
            'consented_at' => now()->toIso8601String(),
        ];
        $profile->save();

        return $profile;
    }

    public function revoke(User $user): Profile
    {
        $profile = Profile::firstOrCreate(['user_id' => $user->id]);
        $profile->ai_consent = ['enabled' => false, 'provider' => null, 'scope' => [], 'revoked_at' => now()->toIso8601String()];
        $profile->save();

        return $profile;
    }

    public function gate(User $user, string $purpose, ?string $provider = null): void
    {
        $state = $this->state($user);
        if (! $state['enabled']) {
            throw new \RuntimeException('AI consent required before analyzing profile or job data.');
        }
        if (! in_array($purpose, $state['scope'], true) && ! in_array('all', $state['scope'], true)) {
            throw new \RuntimeException('AI consent does not cover: ' . $purpose);
        }
        $settings = AiSetting::current();
        $active = $provider ?: ($settings->active_provider ?: config('ai.default_provider', 'openrouter'));
        if ($settings->apiKeyFor($active) === null && ! in_array($active, ['ollama', 'mock'], true)) {
            throw new \RuntimeException('AI provider is not configured for consented analysis.');
        }
    }
}
