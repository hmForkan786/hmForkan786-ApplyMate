<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class AiSetting extends Model
{
    protected $fillable = [
        'active_provider',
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
        return self::firstOrCreate(['id' => 1], [
            'active_provider' => config('ai.default_provider', 'mock'),
            'active_model' => config('ai.providers.mock.default_model', 'mock-model'),
        ]);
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

    public function maskedApiKey(string $provider): ?string
    {
        $key = $this->apiKeyFor($provider);
        if (! $key) {
            return null;
        }

        return str_repeat('*', max(0, strlen($key) - 4)) . substr($key, -4);
    }
}
