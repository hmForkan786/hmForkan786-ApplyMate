<?php

namespace App\Services\Ai\Providers;

use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use Illuminate\Support\Facades\Http;

class OpenAiProvider implements AiProvider
{
    private array $config = [];

    public function name(): string
    {
        return 'openai';
    }

    public function displayName(): string
    {
        return 'OpenAI';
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
        $base = rtrim($this->config['base_url'] ?? 'https://api.openai.com/v1', '/');
        $model = $request->model ?? ($this->config['model'] ?? 'gpt-4o-mini');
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
            ->withToken($key)
            ->post("{$base}/chat/completions", $payload);

        if (! $response->successful()) {
            throw new \RuntimeException('OpenAI request failed: ' . $response->status());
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

        // Minimal models list check
        $base = rtrim($this->config['base_url'] ?? 'https://api.openai.com/v1', '/');

        try {
            $response = Http::timeout(10)->withToken($this->config['api_key'])->get("{$base}/models");

            return $response->successful()
                ? ['ok' => true, 'message' => 'OpenAI connection successful.']
                : ['ok' => false, 'message' => 'OpenAI returned status ' . $response->status() . '.'];
        } catch (\Throwable $e) {
            return ['ok' => false, 'message' => 'Could not reach OpenAI.'];
        }
    }
}
