<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\AiSetting;
use App\Models\AiUsageLog;
use App\Services\Ai\AiProviderFactory;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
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
            'active_model' => $settings->active_model,
            'temperature' => (float) $settings->temperature,
            'max_tokens' => (int) $settings->max_tokens,
            'providers' => $this->providers()->getData(true)['providers'],
        ]);
    }

    public function updateSettings(Request $request): JsonResponse
    {
        $data = $request->validate([
            'active_provider' => ['required', 'string', 'in:mock,openai,openrouter,ollama'],
            'active_model' => ['nullable', 'string', 'max:120'],
            'api_key' => ['nullable', 'string', 'max:500'],
            'base_url' => ['nullable', 'url', 'max:500'],
            'temperature' => ['nullable', 'numeric', 'min:0', 'max:2'],
            'max_tokens' => ['nullable', 'integer', 'min:1', 'max:8192'],
        ]);

        $settings = AiSetting::current();
        $settings->active_provider = $data['active_provider'];
        if (array_key_exists('active_model', $data)) {
            $settings->active_model = $data['active_model'];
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

        $settings->save();

        return response()->json([
            'message' => 'Settings updated.',
            'active_provider' => $settings->active_provider,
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

        $summary = [
            'total_requests' => AiUsageLog::count(),
            'successful' => AiUsageLog::where('success', true)->count(),
            'failed' => AiUsageLog::where('success', false)->count(),
        ];

        return response()->json([
            'summary' => $summary,
            'logs' => $logs,
        ]);
    }
}
