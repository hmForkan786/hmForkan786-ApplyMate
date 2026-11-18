<?php

namespace App\Services\Ai\Providers;

use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use Illuminate\Support\Facades\Http;

class OpenRouterProvider implements AiProvider
{
    private array $config = [];

    public function name(): string
    {
        return 'openrouter';
    }

    public function displayName(): string
    {
        return 'OpenRouter';
    }

    public function requiresApiKey(): bool
    {
        return true;
    }

    public function configure(array $config): void
    {
        $this->config = $config;
    }

    public function chat(AiRequest $request): AiResponse
    {
        $base = rtrim($this->config['base_url'] ?? 'https://openrouter.ai/api/v1', '/');
        $model = $request->model ?? ($this->config['model'] ?? 'openai/gpt-4o-mini');
        $key = $this->config['api_key'] ?? '';

        $payload = [
            'model' => $model,
            'messages' => array_map(fn ($m) => $m->toArray(), $request->messages),
            'temperature' => $request->temperature,
            'max_tokens' => $request->maxTokens,
        ];
        if ($request->jsonMode) {
            $payload['response_format'] = ['type' => 'json_object'];
        }

        $response = Http::timeout(60)
            ->withHeaders([
                'Authorization' => 'Bearer ' . $key,
                'HTTP-Referer' => $this->config['referer'] ?? 'http://localhost',
                'X-Title' => $this->config['title'] ?? 'ApplyMate',
            ])
            ->post("{$base}/chat/completions", $payload);

        if (! $response->successful()) {
            throw new \RuntimeException('OpenRouter request failed: ' . $response->status());
        }

        $data = $response->json();
        $usage = $data['usage'] ?? [];

        return new AiResponse(
            content: $data['choices'][0]['message']['content'] ?? '',
            provider: $this->name(),
            model: $data['model'] ?? $model,
            usage: new AiUsage(
                promptTokens: $usage['prompt_tokens'] ?? null,
                completionTokens: $usage['completion_tokens'] ?? null,
                totalTokens: $usage['total_tokens'] ?? null,
            ),
        );
    }

    public function testConnection(): array
    {
        if (empty($this->config['api_key'])) {
            return ['ok' => false, 'message' => 'API key is not configured.'];
        }

        $base = rtrim($this->config['base_url'] ?? 'https://openrouter.ai/api/v1', '/');

        try {
            $response = Http::timeout(10)
                ->withHeaders(['Authorization' => 'Bearer ' . $this->config['api_key']])
                ->get("{$base}/models");

            return $response->successful()
                ? ['ok' => true, 'message' => 'OpenRouter connection successful.']
                : ['ok' => false, 'message' => 'OpenRouter returned status ' . $response->status() . '.'];
        } catch (\Throwable $e) {
            return ['ok' => false, 'message' => 'Could not reach OpenRouter.'];
        }
    }
}
