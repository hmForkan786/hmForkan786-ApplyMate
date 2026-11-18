<?php

namespace App\Services\Ai\Providers;

use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use Illuminate\Support\Facades\Http;

class MockProvider implements AiProvider
{
    private array $config = [];

    public function name(): string
    {
        return 'mock';
    }

    public function displayName(): string
    {
        return 'Mock (testing)';
    }

    public function requiresApiKey(): bool
    {
        return false;
    }

    public function configure(array $config): void
    {
        $this->config = $config;
    }

    public function chat(AiRequest $request): AiResponse
    {
        $last = '';
        foreach ($request->messages as $m) {
            if ($m->role === 'user') {
                $last = $m->content;
            }
        }

        return new AiResponse(
            content: 'Mock response to: ' . $last,
            provider: $this->name(),
            model: $request->model ?? ($this->config['model'] ?? 'mock-model'),
            usage: new AiUsage(promptTokens: 10, completionTokens: 5, totalTokens: 15),
        );
    }

    public function testConnection(): array
    {
        return ['ok' => true, 'message' => 'Mock provider is always available.'];
    }
}
