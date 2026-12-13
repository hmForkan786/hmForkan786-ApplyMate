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

/**
 * Local text-generation adapter. It never downloads a model; a configured
 * model must already be installed in the local runtime.
 */
class OllamaProvider implements AiProvider
{
    use HandlesProviderErrors;

    private array $config = [];

    /** Cached for this instance so health check and chat do not duplicate the tags request. */
    private ?array $installedModels = null;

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
        $base = $this->baseUrl();
        $model = $request->model ?? $this->configuredModel();

        // Validate required capabilities before any generation attempt. Local
        // AI does not support OpenAI-style JSON schemas or max_completion_tokens.
        $attempt = clone $request;
        $attempt->model = $model;
        app(\App\Services\Ai\ModelCatalog\AiParameterNormalizer::class)
            ->normalize($this->name(), $attempt);

        // Verify availability first: this avoids the runtime silently pulling
        // a missing model or consuming GPU resources without approval.
        $this->ensureModelAvailable($model);

        try {
            $response = Http::timeout($this->timeoutSeconds())
                ->connectTimeout($this->connectTimeoutSeconds())
                ->post("{$base}/api/chat", [
                    'model' => $model,
                    'messages' => array_map(fn ($m) => $m->toArray(), $request->messages),
                    'stream' => false,
                    'options' => [
                        'temperature' => $request->temperature,
                        'num_predict' => $request->maxCompletionTokens ?? $request->maxTokens,
                    ],
                ]);
        } catch (ConnectionException $e) {
            $this->throwForConnection($e, $this->displayName());
        }

        $this->throwForResponse($response, $this->displayName());

        $data = $response->json();

        return new AiResponse(
            content: (string) ($data['message']['content'] ?? ''),
            provider: $this->name(),
            model: $data['model'] ?? $model,
            usage: new AiUsage(
                promptTokens: $data['prompt_eval_count'] ?? null,
                completionTokens: $data['eval_count'] ?? null,
                totalTokens: isset($data['prompt_eval_count'], $data['eval_count'])
                    ? (int) $data['prompt_eval_count'] + (int) $data['eval_count']
                    : null,
            ),
        );
    }

    public function testConnection(): array
    {
        $model = $this->configuredModel();

        try {
            $names = $this->installedModels();
        } catch (AiProviderException $e) {
            return ['ok' => false, 'message' => $e->getMessage()];
        }

        if (! in_array($model, $names, true)) {
            return [
                'ok' => false,
                'message' => "Local model '{$model}' is not installed. No model was downloaded.",
            ];
        }

        return ['ok' => true, 'message' => "Local AI is reachable and model '{$model}' is available."];
    }

    private function baseUrl(): string
    {
        return rtrim($this->config['base_url'] ?? config('ai.providers.ollama.base_url'), '/');
    }

    private function configuredModel(): string
    {
        return (string) ($this->config['model'] ?? config('ai.providers.ollama.default_model'));
    }

    /** @return list<string> */
    private function installedModels(): array
    {
        if ($this->installedModels !== null) {
            return $this->installedModels;
        }

        try {
            $response = Http::timeout($this->connectTimeoutSeconds())
                ->get($this->baseUrl() . '/api/tags');
        } catch (ConnectionException $e) {
            $this->throwForConnection($e, $this->displayName());
        }

        $this->throwForResponse($response, $this->displayName());

        $models = $response->json('models') ?? [];

        return $this->installedModels = array_values(array_filter(array_map(
            fn ($item) => (string) ($item['name'] ?? ''),
            is_array($models) ? $models : [],
        )));
    }

    private function ensureModelAvailable(string $model): void
    {
        if (! in_array($model, $this->installedModels(), true)) {
            throw new AiProviderException(
                "Local model '{$model}' is not installed. No model was downloaded.",
                $this->displayName(),
                'configuration',
            );
        }
    }
}
