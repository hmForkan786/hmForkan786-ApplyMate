<?php

namespace App\Services\Ai;

use App\Models\AiSetting;
use App\Models\AiUsageLog;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use Illuminate\Support\Facades\Log;

class AiService
{
    public function __construct(private AiProviderFactory $factory) {}

    public function chat(AiRequest $request, ?int $userId = null, string $operation = 'chat'): AiResponse
    {
        $settings = AiSetting::current();
        $provider = $this->factory->fromSettings($settings);

        if ($request->model === null) {
            $request->model = $settings->active_model ?: config("ai.providers.{$settings->active_provider}.default_model");
        }

        $start = microtime(true);
        $success = true;
        $errorMessage = null;
        $response = null;

        try {
            $response = $provider->chat($request);
        } catch (\Throwable $e) {
            $success = false;
            $errorMessage = 'Provider error';
            Log::warning('AI provider error', ['provider' => $provider->name(), 'operation' => $operation]);
        }

        $durationMs = (int) round((microtime(true) - $start) * 1000);

        AiUsageLog::create([
            'user_id' => $userId,
            'provider' => $provider->name(),
            'model' => $request->model,
            'operation' => $operation,
            'prompt_tokens' => $response?->usage?->promptTokens,
            'completion_tokens' => $response?->usage?->completionTokens,
            'total_tokens' => $response?->usage?->totalTokens,
            'estimated_cost' => $response?->estimatedCost,
            'duration_ms' => $durationMs,
            'success' => $success,
            'error_message' => $errorMessage,
        ]);

        if (! $success) {
            throw new \RuntimeException('AI request failed.');
        }

        return $response;
    }

    public function testProvider(?string $provider = null): array
    {
        $settings = AiSetting::current();
        $instance = $this->factory->fromSettings($settings, $provider);

        return $instance->testConnection();
    }
}
