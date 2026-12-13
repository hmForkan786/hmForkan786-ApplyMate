<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\AiSetting;
use App\Models\AiUsageLog;
use App\Services\Ai\AiProviderFactory;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\ModelCatalog\AiQuotaService;
use App\Services\Ai\ModelCatalog\ModelCatalogService;
use App\Services\Ai\ModelCatalog\ModelEligibilityService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class AiController extends Controller
{
    public function __construct(private AiService $aiService) {}

    public function providers(): JsonResponse
    {
        $settings = AiSetting::current();
        $list = [];

        foreach (AiProviderFactory::supportedProviders() as $name => $meta) {
            $list[] = [
                'name' => $name,
                'display_name' => $meta['display'],
                'requires_api_key' => $meta['requires_api_key'],
                'configured' => $meta['requires_api_key']
                    ? ! empty($settings->apiKeyFor($name))
                    : true,
                'masked_api_key' => $settings->maskedApiKey($name),
                'base_url' => $settings->baseUrlFor($name) ?: config("ai.providers.{$name}.base_url"),
                'is_active' => $settings->active_provider === $name,
            ];
        }

        return response()->json(['providers' => $list]);
    }

    public function settings(): JsonResponse
    {
        $settings = AiSetting::current();

        return response()->json([
            'active_provider' => $settings->active_provider,
            'fallback_provider' => $settings->fallbackProvider(),
            'active_model' => $settings->active_model,
            'temperature' => (float) $settings->temperature,
            'max_tokens' => (int) $settings->max_tokens,
            'configuration_version' => $settings->configurationVersion(),
            'providers' => $this->providers()->getData(true)['providers'],
            'model_status' => $this->modelStatus($settings),
            'safety' => [
                'enforcement_enabled' => (bool) config('ai_safety.policy.enforce', false),
                'live_catalog_enabled' => (bool) config('ai_safety.catalog.live_enabled', false),
                'allow_paid_models' => (bool) config('ai_safety.policy.allow_paid_models', false),
                'allow_unknown_pricing' => (bool) config('ai_safety.policy.allow_unknown_pricing', false),
            ],
            'usage_summary' => $this->usageSummary(),
        ]);
    }

    /**
     * Owner-only model catalog view. Live requests are gated; metadata is
     * informational and never authorizes inference on its own.
     */
    public function models(Request $request): JsonResponse
    {
        $data = $request->validate([
            'search' => ['nullable', 'string', 'max:120'],
            'refresh' => ['nullable', 'boolean'],
        ]);

        $catalog = app(ModelCatalogService::class);
        if (($data['refresh'] ?? false) === true) {
            $catalog->refresh();
        }

        $settings = AiSetting::current();
        $eligibility = app(ModelEligibilityService::class);
        $models = [];

        foreach ($catalog->models($data['search'] ?? null) as $item) {
            $decision = $eligibility->decide('openrouter', (string) ($item['id'] ?? ''));
            $models[] = [
                'id' => $item['id'] ?? null,
                'name' => $item['name'] ?? null,
                'availability' => $item['availability'] ?? null,
                'pricing' => $item['pricing'] ?? null,
                'context_length' => $item['context_length'] ?? null,
                'supported_parameters' => $item['supported_parameters'] ?? [],
                'modalities' => $item['modalities'] ?? [],
                'checked_at' => $item['checked_at'] ?? null,
                'selected' => ($item['id'] ?? null) === $settings->active_model,
                'decision' => $decision['decision'],
                'blocked_reason' => $decision['reason'],
            ];
        }

        return response()->json([
            'live_enabled' => $catalog->isLiveEnabled(),
            'stale' => $catalog->isStale(),
            'last_refresh' => $catalog->lastRefresh(),
            'models' => $models,
        ]);
    }

    /** @return array<string, mixed> */
    private function modelStatus(AiSetting $settings): array
    {
        $provider = $settings->active_provider ?: 'openrouter';
        $model = $settings->active_model;
        $catalog = app(ModelCatalogService::class);
        $meta = $model !== null ? $catalog->forModel($model) : null;
        $decision = app(ModelEligibilityService::class)
            ->decide($provider, $model);

        return [
            'model' => $model,
            'availability' => $meta?->availability ?? ModelEligibilityService::BLOCKED_UNAVAILABLE_MODEL,
            'pricing' => $meta?->pricing ?? 'UNKNOWN',
            'pricing_verified' => $meta !== null && ! $meta->stale,
            'context_length' => $meta?->contextLength,
            'checked_at' => $meta?->checkedAt,
            'decision' => $decision['decision'],
            'blocked_reason' => $decision['reason'],
            'catalog_live_enabled' => $catalog->isLiveEnabled(),
            'catalog_stale' => $catalog->isStale(),
            'last_refresh' => $catalog->lastRefresh(),
        ];
    }

    /** @return array<string, mixed> */
    private function usageSummary(): array
    {
        $quota = app(AiQuotaService::class);
        $counts = $quota->snapshot(null);
        $lastError = AiUsageLog::where('success', false)->latest()->first();
        $hasEstimatedCost = AiUsageLog::whereNotNull('estimated_cost')->exists();

        return [
            'today' => $counts['global_today'],
            'this_month' => $counts['global_month'],
            'blocked' => AiUsageLog::where('operation', 'policy_block')->count(),
            // An unknown estimate must never be displayed as zero.
            'estimated_cost_known' => $hasEstimatedCost,
            'estimated_cost' => $hasEstimatedCost
                ? (float) (AiUsageLog::sum('estimated_cost') ?? 0)
                : null,
            // No persisted actual-cost column exists yet; see implementation report.
            'actual_reported_cost' => null,
            'last_error' => $lastError?->error_message,
        ];
    }

    public function updateSettings(Request $request): JsonResponse
    {
        $data = $request->validate([
            'active_provider' => ['required', 'string', 'in:mock,openai,openrouter,ollama'],
            'fallback_provider' => ['nullable', 'string', 'in:,mock,openai,openrouter,ollama'],
            'active_model' => ['nullable', 'string', 'max:120'],
            'api_key' => ['nullable', 'string', 'max:500'],
            'base_url' => ['nullable', 'url', 'max:500'],
            'temperature' => ['nullable', 'numeric', 'min:0', 'max:2'],
            'max_tokens' => ['nullable', 'integer', 'min:1', 'max:8192'],
        ]);

        $settings = AiSetting::current();
        $providerChanged = $settings->active_provider !== $data['active_provider'];
        $settings->active_provider = $data['active_provider'];
        if (array_key_exists('fallback_provider', $data)) {
            // An empty string explicitly disables fallback.
            $settings->fallback_provider = $data['fallback_provider'];
        }
        if (array_key_exists('active_model', $data) && $data['active_model'] !== null) {
            $settings->active_model = $data['active_model'];
        } elseif ($providerChanged) {
            // Never carry a model name from the previous provider to the new one.
            $settings->active_model = null;
        }
        if (array_key_exists('temperature', $data) && $data['temperature'] !== null) {
            $settings->temperature = $data['temperature'];
        }
        if (array_key_exists('max_tokens', $data) && $data['max_tokens'] !== null) {
            $settings->max_tokens = $data['max_tokens'];
        }

        // Merge api key / base url into provider-specific storage.
        $keys = $settings->api_keys ?? [];
        $urls = $settings->base_urls ?? [];
        if (! empty($data['api_key'])) {
            $keys[$data['active_provider']] = $data['api_key'];
        }
        if (! empty($data['base_url'])) {
            $urls[$data['active_provider']] = $data['base_url'];
        }
        $settings->api_keys = $keys;
        $settings->base_urls = $urls;

        // Default model from config if none provided.
        if (empty($settings->active_model)) {
            $settings->active_model = config("ai.providers.{$settings->active_provider}.default_model");
        }

        // Backend-authoritative model gate. Inactive until live catalog access
        // is approved; once active, a blocked model can never be saved.
        if ((bool) config('ai_safety.policy.enforce', false)
            && is_string($settings->active_model)
            && $settings->active_model !== '') {
            $decision = app(ModelEligibilityService::class)
                ->decide($settings->active_provider, $settings->active_model);
            if ($decision['decision'] !== ModelEligibilityService::ALLOWED) {
                return response()->json([
                    'message' => 'Selected model is not eligible: ' . ($decision['reason'] ?? 'policy_block'),
                    'decision' => $decision['decision'],
                ], 422);
            }
        }

        $settings->save();

        return response()->json([
            'message' => 'Settings updated.',
            'active_provider' => $settings->active_provider,
            'fallback_provider' => $settings->fallbackProvider(),
            'active_model' => $settings->active_model,
        ]);
    }

    public function test(Request $request): JsonResponse
    {
        $data = $request->validate([
            'provider' => ['nullable', 'string', 'in:mock,openai,openrouter,ollama'],
        ]);

        $result = $this->aiService->testProvider($data['provider'] ?? null);

        return response()->json($result);
    }

    public function usage(Request $request): JsonResponse
    {
        $logs = AiUsageLog::latest()->limit(50)->get();

        $summary = array_merge($this->usageSummary(), [
            'total_requests' => AiUsageLog::count(),
            'successful' => AiUsageLog::where('success', true)->count(),
            'failed' => AiUsageLog::where('success', false)->count(),
            'prompt_tokens' => (int) (AiUsageLog::sum('prompt_tokens') ?? 0),
            'completion_tokens' => (int) (AiUsageLog::sum('completion_tokens') ?? 0),
        ]);

        return response()->json([
            'summary' => $summary,
            'logs' => $logs,
        ]);
    }
}
