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

class OpenAiProvider implements AiProvider
{
    use HandlesProviderErrors;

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
        $base = rtrim($this->config['base_url'] ?? config('ai.providers.openai.base_url'), '/');
        $model = $request->model ?? ($this->config['model'] ?? config('ai.providers.openai.default_model'));
        $key = (string) ($this->config['api_key'] ?? '');

        if ($key === '') {
            throw AiProviderException::configuration($this->displayName());
        }

        // Validate required capabilities with the shared normalizer before any
        // HTTP request. OpenAI keeps its own payload shape for compatibility.
        $attempt = clone $request;
        $attempt->model = $model;
        app(\App\Services\Ai\ModelCatalog\AiParameterNormalizer::class)
            ->normalize($this->name(), $attempt);

        $payload = [
            'model' => $model,
            'messages' => array_map(fn ($m) => $m->toArray(), $request->messages),
            'temperature' => $request->temperature,
            'max_tokens' => $request->maxCompletionTokens ?? $request->maxTokens,
        ];
        if ($request->jsonMode || $request->responseFormat === 'json_object') {
            $payload['response_format'] = ['type' => 'json_object'];
        }
        if ($request->responseSchema !== null) {
            $payload['response_format'] = [
                'type' => 'json_schema',
                'json_schema' => [
                    'name' => is_string($request->responseSchema['title'] ?? null)
                        ? $request->responseSchema['title']
                        : 'applymate_response',
                    'strict' => true,
                    'schema' => $request->responseSchema,
                ],
            ];
        }

        try {
            $response = Http::timeout($this->timeoutSeconds())
                ->connectTimeout($this->connectTimeoutSeconds())
                ->withToken($key)
                ->post("{$base}/chat/completions", $payload);
        } catch (ConnectionException $e) {
            $this->throwForConnection($e, $this->displayName());
        }

        $this->throwForResponse($response, $this->displayName());

        $data = $response->json();
        $usage = is_array($data['usage'] ?? null) ? $data['usage'] : [];

        return new AiResponse(
            content: (string) ($data['choices'][0]['message']['content'] ?? ''),
            provider: $this->name(),
            model: $data['model'] ?? $model,
            usage: new AiUsage(
                promptTokens: $usage['prompt_tokens'] ?? null,
                completionTokens: $usage['completion_tokens'] ?? null,
                totalTokens: $usage['total_tokens'] ?? null,
            ),
            actualCost: is_numeric($usage['cost'] ?? null) ? (float) $usage['cost'] : null,
            responseId: is_string($data['id'] ?? null) ? $data['id'] : null,
        );
    }

    public function testConnection(): array
    {
        if (empty($this->config['api_key'])) {
            return ['ok' => false, 'message' => 'OpenAI API key is not configured.'];
        }

        $base = rtrim($this->config['base_url'] ?? config('ai.providers.openai.base_url'), '/');

        try {
            $response = Http::timeout($this->connectTimeoutSeconds())
                ->withToken($this->config['api_key'])
                ->get("{$base}/models");
        } catch (ConnectionException $e) {
            return ['ok' => false, 'message' => 'Could not reach OpenAI.'];
        }

        if ($response->status() === 401 || $response->status() === 403) {
            return ['ok' => false, 'message' => 'OpenAI rejected the configured API key.'];
        }

        return $response->successful()
            ? ['ok' => true, 'message' => 'OpenAI connection successful.']
            : ['ok' => false, 'message' => 'OpenAI is unavailable (HTTP ' . $response->status() . ').'];
    }
}
