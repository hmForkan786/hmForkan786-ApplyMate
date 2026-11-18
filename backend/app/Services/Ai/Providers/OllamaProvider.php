<?php

namespace App\Services\Ai\Providers;

use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use Illuminate\Support\Facades\Http;

class OllamaProvider implements AiProvider
{
    private array $config = [];

    public function name(): string
    {
        return 'ollama';
    }

    public function displayName(): string
    {
        return 'Ollama (local)';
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
        $base = rtrim($this->config['base_url'] ?? 'http://127.0.0.1:11434', '/');
        $model = $request->model ?? ($this->config['model'] ?? 'llama3');

        $response = Http::timeout(60)->post("{$base}/api/chat", [
            'model' => $model,
            'messages' => array_map(fn ($m) => $m->toArray(), $request->messages),
            'stream' => false,
            'options' => [
                'temperature' => $request->temperature,
                'num_predict' => $request->maxTokens,
            ],
        ]);

        if (! $response->successful()) {
            throw new \RuntimeException('Ollama request failed: ' . $response->status());
        }

        $data = $response->json();

        return new AiResponse(
            content: $data['message']['content'] ?? '',
            provider: $this->name(),
            model: $data['model'] ?? $model,
            usage: new AiUsage(
                promptTokens: $data['prompt_eval_count'] ?? null,
                completionTokens: $data['eval_count'] ?? null,
                totalTokens: isset($data['prompt_eval_count'], $data['eval_count']) ? $data['prompt_eval_count'] + $data['eval_count'] : null,
            ),
        );
    }

    public function testConnection(): array
    {
        $base = rtrim($this->config['base_url'] ?? 'http://127.0.0.1:11434', '/');

        try {
            $response = Http::timeout(5)->get("{$base}/api/tags");

            return $response->successful()
                ? ['ok' => true, 'message' => 'Ollama is reachable.']
                : ['ok' => false, 'message' => 'Ollama returned status ' . $response->status() . '.'];
        } catch (\Throwable $e) {
            return ['ok' => false, 'message' => 'Could not reach Ollama.'];
        }
    }
}
