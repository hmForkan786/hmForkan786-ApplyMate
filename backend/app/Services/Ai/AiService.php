<?php

namespace App\Services\Ai;

use App\Models\AiSetting;
use App\Models\AiUsageLog;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\Exceptions\AiAllProvidersFailedException;
use App\Services\Ai\Exceptions\AiModelPolicyException;
use App\Services\Ai\Exceptions\AiProviderException;
use App\Services\Ai\ModelCatalog\ModelEligibilityService;
use Illuminate\Support\Facades\Log;

class AiService
{
    public function __construct(
        private AiProviderFactory $factory,
        private ModelEligibilityService $eligibility,
    ) {}

    /**
     * Send a request through the configured provider and, on eligible failures
     * only, the configured fallback. Each provider is attempted at most once.
     */
    public function chat(AiRequest $request, ?int $userId = null, string $operation = 'chat'): AiResponse
    {
        $settings = AiSetting::current();
        $primary = $settings->active_provider ?: (string) config('ai.default_provider', 'openrouter');
        $fallback = $settings->fallbackProvider();
        $chain = array_values(array_unique(array_filter([$primary, $fallback])));

        if ($chain === []) {
            throw new AiAllProvidersFailedException([]);
        }

        $attempts = [];

        foreach ($chain as $index => $providerName) {
            $instance = $this->factory->fromSettings($settings, $providerName);
            $attemptRequest = clone $request;

            // One authoritative, fail-closed eligibility decision before any
            // provider is contacted. Inactive by default until live catalog
            // verification is approved; provider-level blocks still apply.
            $modelForCheck = $attemptRequest->model
                ?? config("ai.providers.{$providerName}.default_model");
            $decision = $this->eligibility->decide(
                $providerName,
                is_string($modelForCheck) ? $modelForCheck : null,
                $attemptRequest,
                $userId,
            );
            if ($decision['decision'] !== ModelEligibilityService::ALLOWED) {
                $reason = $decision['reason'] ?? 'policy_block';
                AiUsageLog::create([
                    'user_id' => $userId,
                    'provider' => $providerName,
                    'model' => $modelForCheck,
                    'operation' => 'policy_block',
                    'success' => false,
                    'error_message' => $decision['decision'] . ':' . $reason,
                ]);
                throw AiModelPolicyException::blocked($decision['decision'], $reason);
            }

            if ($index === 0) {
                if ($attemptRequest->model === null) {
                    $attemptRequest->model = $settings->active_model
                        ?: config("ai.providers.{$providerName}.default_model");
                }
            } else {
                // The fallback must never inherit the primary's model name.
                $attemptRequest->model = null;

                $health = $instance->testConnection();
                if (! $health['ok']) {
                    $error = new AiProviderException(
                        'Fallback provider ' . $instance->displayName() . ' is unavailable: ' . $health['message'],
                        $providerName,
                        'configuration',
                    );
                    $this->logAttempt($userId, $providerName, null, $operation, null, false, $error->getMessage(), 0);
                    $attempts[] = [
                        'provider' => $providerName,
                        'category' => 'configuration',
                        'message' => $error->getMessage(),
                    ];

                    continue;
                }
            }

            $start = microtime(true);
            $response = null;
            $failure = null;

            try {
                $response = $instance->chat($attemptRequest);
            } catch (AiProviderException $e) {
                $failure = $e;
            } catch (\Throwable $e) {
                // Unexpected application errors are never hidden by fallback.
                Log::error('AI provider unexpected error', ['provider' => $providerName, 'operation' => $operation]);
                $failure = new AiProviderException(
                    $instance->displayName() . ' request could not be completed.',
                    $providerName,
                    'unknown',
                );
            }

            $durationMs = (int) round((microtime(true) - $start) * 1000);
            $this->logAttempt(
                $userId,
                $providerName,
                $response?->model ?? $attemptRequest->model,
                $operation,
                $response,
                $failure === null,
                $failure?->getMessage(),
                $durationMs,
            );

            if ($failure === null) {
                return $response;
            }

            $attempts[] = [
                'provider' => $providerName,
                'category' => $failure->category,
                'message' => $failure->getMessage(),
            ];

            if (! $failure->fallbackEligible) {
                // Authentication and configuration issues must reach the user.
                throw $failure;
            }
        }

        throw new AiAllProvidersFailedException($attempts);
    }

    public function testProvider(?string $provider = null): array
    {
        $settings = AiSetting::current();
        $instance = $this->factory->fromSettings($settings, $provider ?? $settings->active_provider);

        return $instance->testConnection();
    }

    private function logAttempt(
        ?int $userId,
        string $provider,
        ?string $model,
        string $operation,
        ?AiResponse $response,
        bool $success,
        ?string $errorMessage,
        int $durationMs,
    ): void {
        AiUsageLog::create([
            'user_id' => $userId,
            'provider' => $provider,
            'model' => $model,
            'operation' => $operation,
            'prompt_tokens' => $response?->usage?->promptTokens,
            'completion_tokens' => $response?->usage?->completionTokens,
            'total_tokens' => $response?->usage?->totalTokens,
            // Only locally computed estimates live here; provider-reported cost
            // is kept separate and cannot be persisted without a schema change.
            'estimated_cost' => $response?->estimatedCost,
            'duration_ms' => $durationMs,
            'success' => $success,
            'error_message' => $errorMessage,
        ]);

        if ($response?->actualCost !== null) {
            // Observability only, never treated as persisted accounting data.
            Log::info('AI provider reported cost', [
                'provider' => $provider,
                'operation' => $operation,
                'model' => $model,
                'response_id' => $response->responseId,
            ]);
        }
    }
}
