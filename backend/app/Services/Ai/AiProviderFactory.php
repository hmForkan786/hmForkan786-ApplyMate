<?php

namespace App\Services\Ai;

use App\Models\AiSetting;
use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\Providers\MockProvider;
use App\Services\Ai\Providers\OllamaProvider;
use App\Services\Ai\Providers\OpenAiProvider;
use App\Services\Ai\Providers\OpenRouterProvider;

class AiProviderFactory
{
    public static function make(string $provider, array $config = []): AiProvider
    {
        $instance = match ($provider) {
            'openai' => new OpenAiProvider(),
            'openrouter' => new OpenRouterProvider(),
            'ollama' => new OllamaProvider(),
            'mock' => new MockProvider(),
            // An unknown provider must never silently become a mock in a
            // deployed application.
            default => throw new \InvalidArgumentException("Unsupported AI provider: {$provider}"),
        };

        $instance->configure($config);

        return $instance;
    }

    public static function fromSettings(AiSetting $settings, ?string $provider = null): AiProvider
    {
        $provider = $provider ?? $settings->active_provider;

        $config = [
            'model' => $settings->active_model,
            'api_key' => $settings->apiKeyFor($provider),
            'base_url' => $settings->baseUrlFor($provider),
            'temperature' => (float) $settings->temperature,
            'max_tokens' => (int) $settings->max_tokens,
        ];

        // Fall back to config defaults for model if not set
        if (empty($config['model']) || $provider !== $settings->active_provider) {
            $config['model'] = config("ai.providers.{$provider}.default_model");
        }
        if (empty($config['base_url'])) {
            $config['base_url'] = config("ai.providers.{$provider}.base_url");
        }

        return self::make($provider, $config);
    }

    public static function supportedProviders(): array
    {
        return [
            'mock' => ['name' => 'mock', 'display' => 'Mock (testing)', 'requires_api_key' => false],
            'openai' => ['name' => 'openai', 'display' => 'OpenAI', 'requires_api_key' => true],
            'openrouter' => ['name' => 'openrouter', 'display' => 'OpenRouter', 'requires_api_key' => true],
            'ollama' => ['name' => 'ollama', 'display' => 'Ollama (local)', 'requires_api_key' => false],
        ];
    }
}
