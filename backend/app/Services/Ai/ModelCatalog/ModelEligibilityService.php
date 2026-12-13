<?php

namespace App\Services\Ai\ModelCatalog;

use App\Services\Ai\DTOs\AiRequest;

/**
 * Single authoritative pre-dispatch decision. Frontend checks are informational
 * only; this service is the backend enforcement point.
 */
class ModelEligibilityService
{
    public const ALLOWED = 'ALLOWED';
    public const BLOCKED_PAID_MODEL = 'BLOCKED_PAID_MODEL';
    public const BLOCKED_UNKNOWN_PRICING = 'BLOCKED_UNKNOWN_PRICING';
    public const BLOCKED_UNAVAILABLE_MODEL = 'BLOCKED_UNAVAILABLE_MODEL';
    public const BLOCKED_UNSUPPORTED_CAPABILITY = 'BLOCKED_UNSUPPORTED_CAPABILITY';
    public const BLOCKED_PROVIDER_DISABLED = 'BLOCKED_PROVIDER_DISABLED';
    public const BLOCKED_USAGE_LIMIT = 'BLOCKED_USAGE_LIMIT';

    public function __construct(
        private readonly ModelCatalogService $catalog,
        private readonly AiQuotaService $quota,
    ) {}

    /** @return array{decision:string,reason:?string,metadata:?array<string,mixed>} */
    public function decide(string $provider, ?string $modelId, ?AiRequest $request = null, ?int $userId = null): array
    {
        $metadata = null;
        $meta = $modelId !== null ? $this->catalog->forModel($modelId) : null;
        if ($meta !== null) {
            $metadata = $meta->toArray();
        }

        // Master gate: while live catalog access is not approved, all policy
        // enforcement is off so existing AI features keep working unchanged.
        if (! (bool) config('ai_safety.policy.enforce', false)) {
            return [
                'decision' => self::ALLOWED,
                'reason' => 'catalog_enforcement_not_enabled',
                'metadata' => $metadata,
            ];
        }

        $providerCheck = $this->providerCheck($provider);
        if ($providerCheck !== null) {
            return $this->blocked($providerCheck[0], $providerCheck[1], $metadata);
        }

        // Only OpenRouter uses the OpenRouter catalog. Local AI and mock models
        // are validated by their own availability check in the adapter; OpenAI
        // is governed by explicit owner enablement, not catalog pricing.
        if ($provider !== 'openrouter') {
            $quota = $this->quota->check($userId, null);
            if ($quota['decision'] === AiQuotaService::BLOCKED_USAGE_LIMIT) {
                return $this->blocked(self::BLOCKED_USAGE_LIMIT, (string) $quota['reason'], $metadata);
            }

            return ['decision' => self::ALLOWED, 'reason' => null, 'metadata' => $metadata];
        }

        if (! $this->validModelId($provider, $modelId)) {
            return $this->blocked(self::BLOCKED_UNAVAILABLE_MODEL, 'invalid_model_id', $metadata);
        }

        if ($meta === null) {
            return $this->blocked(self::BLOCKED_UNAVAILABLE_MODEL, 'model_not_found_in_catalog', $metadata);
        }
        if ($meta->stale) {
            return $this->blocked(self::BLOCKED_UNKNOWN_PRICING, 'stale_catalog_metadata', $metadata);
        }

        if ($meta->availability === ModelMetadata::DEPRECATED
            && ! (bool) config('ai_safety.policy.allow_deprecated_models', false)) {
            return $this->blocked(self::BLOCKED_UNAVAILABLE_MODEL, 'deprecated_model', $metadata);
        }
        if (in_array($meta->availability, [ModelMetadata::UNAVAILABLE, ModelMetadata::UNKNOWN], true)) {
            return $this->blocked(self::BLOCKED_UNAVAILABLE_MODEL, 'model_unavailable', $metadata);
        }

        if ($meta->pricing === ModelMetadata::PAID
            && ! (bool) config('ai_safety.policy.allow_paid_models', false)) {
            return $this->blocked(self::BLOCKED_PAID_MODEL, 'paid_model_policy', $metadata);
        }
        if ($meta->pricing === ModelMetadata::UNKNOWN_PRICING
            && ! (bool) config('ai_safety.policy.allow_unknown_pricing', false)) {
            return $this->blocked(self::BLOCKED_UNKNOWN_PRICING, 'pricing_not_verified', $metadata);
        }

        $capability = $this->capabilityCheck($meta, $request);
        if ($capability !== null) {
            return $this->blocked(self::BLOCKED_UNSUPPORTED_CAPABILITY, $capability, $metadata);
        }

        $quota = $this->quota->check($userId, $request);
        if ($quota['decision'] === AiQuotaService::BLOCKED_USAGE_LIMIT) {
            return $this->blocked(self::BLOCKED_USAGE_LIMIT, (string) $quota['reason'], $metadata);
        }

        return ['decision' => self::ALLOWED, 'reason' => null, 'metadata' => $metadata];
    }

    /** @return array{0:string,1:string}|null */
    private function providerCheck(string $provider): ?array
    {
        if ($provider === 'openai' && ! (bool) config('ai_safety.policy.openai_enabled', false)) {
            return [self::BLOCKED_PROVIDER_DISABLED, 'openai_provider_disabled'];
        }
        $enabled = config('ai_safety.policy.enabled_providers', ['openrouter', 'ollama', 'mock']);
        if (! is_array($enabled) || ! in_array($provider, $enabled, true)) {
            return [self::BLOCKED_PROVIDER_DISABLED, 'provider_not_enabled'];
        }

        return null;
    }

    private function validModelId(string $provider, ?string $modelId): bool
    {
        if (! is_string($modelId) || $modelId === '' || mb_strlen($modelId) > 120) {
            return false;
        }
        if ($provider === 'mock') {
            return true;
        }
        if ($provider === 'openrouter') {
            return preg_match('/^[a-z0-9][a-z0-9_.-]*\/[A-Za-z0-9][A-Za-z0-9_.:-]*$/', $modelId) === 1;
        }

        return preg_match('/^[A-Za-z0-9][A-Za-z0-9_.:-]*$/', $modelId) === 1;
    }

    private function capabilityCheck(ModelMetadata $meta, ?AiRequest $request): ?string
    {
        if ($request === null || $request->requiredCapabilities === []) {
            return null;
        }

        $supported = array_map('strtolower', $meta->supportedParameters);
        if ($supported === []) {
            // The catalog does not publish capability metadata for this model;
            // report it as unverified rather than assuming support.
            return 'model_capabilities_unverified';
        }

        $map = [
            'json_schema' => ['response_format', 'json_schema', 'structured_outputs'],
            'json_object' => ['response_format', 'json_object'],
            'max_completion_tokens' => ['max_completion_tokens', 'max_tokens'],
            'top_p' => ['top_p'],
            'stop' => ['stop'],
            'streaming' => ['stream'],
        ];

        foreach ($request->requiredCapabilities as $capability) {
            $aliases = $map[$capability] ?? [$capability];
            if (array_intersect($aliases, $supported) === []) {
                return 'unsupported_capability:' . $capability;
            }
        }

        return null;
    }

    /** @param array<string,mixed>|null $metadata @return array{decision:string,reason:?string,metadata:?array<string,mixed>} */
    private function blocked(string $decision, string $reason, ?array $metadata): array
    {
        return ['decision' => $decision, 'reason' => $reason, 'metadata' => $metadata];
    }
}
