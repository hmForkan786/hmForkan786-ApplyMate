<?php

namespace App\Services\Ai\ModelCatalog;

use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\Exceptions\AiParameterException;
use Illuminate\Support\Facades\Log;

/**
 * Validates and normalizes request parameters for a specific adapter.
 * Unsupported *required* capabilities are rejected. Unsupported optional
 * parameters are dropped with a warning, never silently.
 */
class AiParameterNormalizer
{
    public function __construct(private readonly ProviderCapabilityRegistry $registry) {}

    /** @return array<string, mixed> */
    public function normalize(string $provider, AiRequest $request): array
    {
        $caps = $this->registry->for($provider);
        $unsupported = $caps->unsupported($request->requiredCapabilities);
        if ($unsupported !== []) {
            throw AiParameterException::unsupported($provider, $unsupported);
        }

        $params = [
            'model' => $request->model,
            'messages' => array_map(fn ($m) => $m->toArray(), $request->messages),
            'temperature' => $request->temperature,
        ];

        if ($provider === 'openrouter' || $provider === 'openai') {
            // OpenRouter deprecates max_tokens in favour of max_completion_tokens.
            $params[$caps->supports(ProviderCapabilities::MAX_COMPLETION_TOKENS)
                ? 'max_completion_tokens'
                : 'max_tokens'] = $request->maxCompletionTokens ?? $request->maxTokens;
        } elseif ($provider === 'ollama') {
            $params['num_predict'] = $request->maxCompletionTokens ?? $request->maxTokens;
        }

        $format = $this->resolveResponseFormat($provider, $request, $caps);
        if ($format !== null) {
            $params['response_format'] = $format['response_format'];
            if (isset($format['provider'])) {
                $params['provider'] = $format['provider'];
            }
        } else {
            $params['json_mode'] = false;
        }

        if ($request->topP !== null) {
            if ($caps->supports(ProviderCapabilities::TOP_P)) {
                $params['top_p'] = $request->topP;
            } else {
                Log::warning('AI parameter dropped: top_p unsupported', ['provider' => $provider]);
            }
        }
        if ($request->stop !== null && $request->stop !== []) {
            if ($caps->supports(ProviderCapabilities::STOP)) {
                $params['stop'] = $request->stop;
            } else {
                Log::warning('AI parameter dropped: stop unsupported', ['provider' => $provider]);
            }
        }
        if ($request->stream) {
            if ($caps->supports(ProviderCapabilities::STREAMING)) {
                $params['stream'] = true;
            } else {
                Log::warning('AI parameter dropped: streaming unsupported', ['provider' => $provider]);
            }
        }

        return $params;
    }

    /** @return array<string, mixed>|null */
    private function resolveResponseFormat(string $provider, AiRequest $request, ProviderCapabilities $caps): ?array
    {
        if ($request->responseSchema !== null) {
            if (! $caps->supports(ProviderCapabilities::JSON_SCHEMA)) {
                if (in_array(ProviderCapabilities::JSON_SCHEMA, $request->requiredCapabilities, true)) {
                    throw AiParameterException::unsupported($provider, [ProviderCapabilities::JSON_SCHEMA]);
                }
                Log::warning('AI structured output downgraded: json_schema unsupported', ['provider' => $provider]);
                return $caps->supports(ProviderCapabilities::JSON_OBJECT)
                    ? ['response_format' => ['type' => 'json_object']]
                    : null;
            }
            $schema = $request->responseSchema;
            $name = is_string($schema['title'] ?? null) && $schema['title'] !== ''
                ? $schema['title']
                : 'applymate_response';

            return [
                'response_format' => [
                    'type' => 'json_schema',
                    'json_schema' => [
                        'name' => $name,
                        'strict' => true,
                        'schema' => $schema,
                    ],
                ],
                // OpenRouter routes only to endpoints that can enforce the schema.
                'provider' => ['require_parameters' => true],
            ];
        }

        if ($request->responseFormat === 'json_object' || $request->jsonMode) {
            if (! $caps->supports(ProviderCapabilities::JSON_OBJECT)) {
                if (in_array(ProviderCapabilities::JSON_OBJECT, $request->requiredCapabilities, true)) {
                    throw AiParameterException::unsupported($provider, [ProviderCapabilities::JSON_OBJECT]);
                }
                Log::warning('AI structured output omitted: json_object unsupported', ['provider' => $provider]);
                return null;
            }

            return ['response_format' => ['type' => 'json_object']];
        }

        return null;
    }
}
