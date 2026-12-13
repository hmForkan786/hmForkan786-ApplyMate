<?php

namespace App\Services\Ai\Providers;

use App\Services\Ai\Concerns\HandlesProviderErrors;
use App\Services\Ai\Contracts\AiProvider;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use App\Services\Ai\Exceptions\AiProviderException;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

class OpenRouterProvider implements AiProvider
{
    use HandlesProviderErrors;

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
        $base = rtrim($this->config['base_url'] ?? config('ai.providers.openrouter.base_url'), '/');
        $model = $request->model ?? ($this->config['model'] ?? config('ai.providers.openrouter.default_model'));
        $key = (string) ($this->config['api_key'] ?? '');

        if ($key === '') {
            throw AiProviderException::configuration($this->displayName());
        }

        // Normalize parameters through the capability layer. Unsupported
        // required capabilities are rejected before any HTTP request is made.
        $attempt = clone $request;
        $attempt->model = $model;
        $normalized = app(\App\Services\Ai\ModelCatalog\AiParameterNormalizer::class)
            ->normalize($this->name(), $attempt);

        $payload = [
            'model' => $normalized['model'],
            'messages' => $normalized['messages'],
            'temperature' => $normalized['temperature'],
            'max_completion_tokens' => $normalized['max_completion_tokens'] ?? $normalized['max_tokens'] ?? $request->maxTokens,
        ];
        if (isset($normalized['response_format']) && is_array($normalized['response_format'])) {
            $payload['response_format'] = $normalized['response_format'];
        }
        // Only send routing preferences when structured output requires them.
        if (isset($normalized['provider']) && isset($payload['response_format']['type'])
            && $payload['response_format']['type'] === 'json_schema') {
            $payload['provider'] = $normalized['provider'];
        }
        foreach (['top_p', 'stop', 'stream'] as $optional) {
            if (array_key_exists($optional, $normalized)) {
                $payload[$optional] = $normalized[$optional];
            }
        }

        try {
            $response = Http::timeout($this->timeoutSeconds())
                ->connectTimeout($this->connectTimeoutSeconds())
                ->withHeaders([
                    'Authorization' => 'Bearer ' . $key,
                    'HTTP-Referer' => $this->config['referer'] ?? config('app.url', 'http://localhost'),
                    'X-Title' => $this->config['title'] ?? 'ApplyMate',
                ])
                ->post("{$base}/chat/completions", $payload);
        } catch (ConnectionException $e) {
            $this->throwForConnection($e, $this->displayName());
        }

        $this->throwForResponse($response, $this->displayName());

        $data = $response->json();
        $usage = is_array($data['usage'] ?? null) ? $data['usage'] : [];

        $choice = is_array($data['choices'][0] ?? null) ? $data['choices'][0] : [];

        return new AiResponse(
            content: (string) ($choice['message']['content'] ?? ''),
            provider: $this->name(),
            model: $data['model'] ?? $model,
            usage: new AiUsage(
                promptTokens: $usage['prompt_tokens'] ?? null,
                completionTokens: $usage['completion_tokens'] ?? null,
                totalTokens: $usage['total_tokens'] ?? null,
                cachedTokens: is_array($usage['prompt_tokens_details'] ?? null)
                    ? ($usage['prompt_tokens_details']['cached_tokens'] ?? null)
                    : null,
            ),
            // Provider-reported cost: actual, never a local estimate.
            actualCost: is_numeric($usage['cost'] ?? null) ? (float) $usage['cost'] : null,
            responseId: is_string($data['id'] ?? null) ? $data['id'] : null,
            finishReason: is_string($choice['finish_reason'] ?? null) ? $choice['finish_reason'] : null,
        );
    }

    public function testConnection(): array
    {
        if (empty($this->config['api_key'])) {
            return ['ok' => false, 'message' => 'OpenRouter API key is not configured.'];
        }

        $base = rtrim($this->config['base_url'] ?? config('ai.providers.openrouter.base_url'), '/');

        try {
            $response = Http::timeout($this->connectTimeoutSeconds())
                ->withHeaders(['Authorization' => 'Bearer ' . $this->config['api_key']])
                ->get("{$base}/models");
        } catch (ConnectionException $e) {
            return ['ok' => false, 'message' => 'Could not reach OpenRouter.'];
        }

        if ($response->status() === 401 || $response->status() === 403) {
            return ['ok' => false, 'message' => 'OpenRouter rejected the configured API key.'];
        }

        return $response->successful()
            ? ['ok' => true, 'message' => 'OpenRouter connection successful.']
            : ['ok' => false, 'message' => 'OpenRouter is unavailable (HTTP ' . $response->status() . ').'];
    }
}
