<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class AiSetting extends Model
{
    protected $fillable = [
        'active_provider',
        'fallback_provider',
        'active_model',
        'api_keys',
        'base_urls',
        'temperature',
        'max_tokens',
    ];

    protected function casts(): array
    {
        return [
            'api_keys' => 'encrypted:array',
            'base_urls' => 'array',
            'temperature' => 'float',
            'max_tokens' => 'integer',
        ];
    }

    public static function current(): self
    {
        $provider = (string) config('ai.default_provider', 'openrouter');

        return self::firstOrCreate(['id' => 1], [
            'active_provider' => $provider,
            'active_model' => config("ai.providers.{$provider}.default_model"),
            'fallback_provider' => config('ai.default_fallback_provider', 'ollama'),
        ]);
    }

    /**
     * Configured fallback provider. Legacy rows created before the setting
     * existed inherit the configured default; an empty string disables it.
     */
    public function fallbackProvider(): ?string
    {
        $value = $this->fallback_provider;

        if ($value === '') {
            return null;
        }

        return $value ?: (string) config('ai.default_fallback_provider', 'ollama');
    }

    public function apiKeyFor(string $provider): ?string
    {
        $keys = $this->api_keys ?? [];

        return $keys[$provider] ?? null;
    }

    public function baseUrlFor(string $provider): ?string
    {
        $urls = $this->base_urls ?? [];

        return $urls[$provider] ?? null;
    }

    /**
     * Cheap revision token for long-running queue workers. A worker can store
     * this value and re-resolve settings when it changes, avoiding stale
     * provider/model choices without clearing Laravel caches.
     */
    public function configurationVersion(): string
    {
        return (string) ($this->updated_at?->getTimestamp() ?? 0);
    }

    public function maskedApiKey(string $provider): ?string
    {
        $key = $this->apiKeyFor($provider);
        if (! $key) {
            return null;
        }

        return str_repeat('*', max(0, strlen($key) - 4)) . substr($key, -4);
    }
}
