<?php

namespace App\Services\Ai\ModelCatalog;

use App\Services\Ai\Exceptions\ModelCatalogException;
use Illuminate\Support\Facades\Cache;

/**
 * Read-only, non-inference catalog layer. Live access is gated by
 * `ai_safety.catalog.live_enabled`; until the owner approves it this service
 * only reads cached metadata and never calls OpenRouter.
 */
class ModelCatalogService
{
    private const MODELS_KEY = 'ai.catalog.models';
    private const REFRESH_KEY = 'ai.catalog.last_refresh';
    private const STALE_KEY = 'ai.catalog.stale';

    public function __construct(private readonly ModelCatalogClient $client) {}

    public function isLiveEnabled(): bool
    {
        return (bool) config('ai_safety.catalog.live_enabled', false);
    }

    /** @return list<array<string, mixed>> */
    public function models(?string $search = null, bool $force = false): array
    {
        $models = $this->cachedModels($force);
        if ($search === null || $search === '') {
            return $models;
        }

        $needle = mb_strtolower(trim($search));

        return array_values(array_filter(
            $models,
            fn (array $m) => str_contains(mb_strtolower((string) ($m['id'] ?? '')), $needle)
                || str_contains(mb_strtolower((string) ($m['name'] ?? '')), $needle),
        ));
    }

    public function forModel(string $modelId): ?ModelMetadata
    {
        $cached = $this->cachedModels(false);
        foreach ($cached as $item) {
            if (($item['id'] ?? null) === $modelId) {
                $meta = ModelMetadata::fromArray($this->hydrateRaw($item));
                $meta->stale = (bool) Cache::get(self::STALE_KEY, false);
                return $meta;
            }
        }

        if (! $this->isLiveEnabled()) {
            return null;
        }

        try {
            $raw = $this->client->model($modelId);
            if ($raw === []) {
                return null;
            }
            $meta = ModelMetadata::fromArray($raw);
            $this->rememberModel($meta);
            return $meta;
        } catch (ModelCatalogException) {
            return null;
        }
    }

    /** @return array{ok:bool,count:int,error:?string} */
    public function refresh(): array
    {
        if (! $this->isLiveEnabled()) {
            return ['ok' => false, 'count' => 0, 'error' => 'live_catalog_disabled'];
        }

        try {
            $raw = $this->client->models();
        } catch (ModelCatalogException $e) {
            Cache::put(self::STALE_KEY, true, $this->ttl());
            return ['ok' => false, 'count' => 0, 'error' => $e->category];
        }

        $normalized = [];
        foreach ($raw as $item) {
            $meta = ModelMetadata::fromArray($item);
            $normalized[] = $meta->toArray();
        }

        Cache::put(self::MODELS_KEY, $normalized, $this->ttl());
        Cache::put(self::REFRESH_KEY, now()->toIso8601String(), $this->ttl());
        Cache::put(self::STALE_KEY, false, $this->ttl());

        return ['ok' => true, 'count' => count($normalized), 'error' => null];
    }

    public function lastRefresh(): ?string
    {
        $value = Cache::get(self::REFRESH_KEY);

        return is_string($value) ? $value : null;
    }

    public function isStale(): bool
    {
        return (bool) Cache::get(self::STALE_KEY, false);
    }

    /** @return list<array<string, mixed>> */
    private function cachedModels(bool $force): array
    {
        if ($force) {
            $this->refresh();
        }

        $cached = Cache::get(self::MODELS_KEY);
        if (is_array($cached)) {
            return array_values(array_filter($cached, 'is_array'));
        }

        if (! $this->isLiveEnabled()) {
            return [];
        }

        $result = $this->refresh();
        if (! $result['ok']) {
            return [];
        }

        return $this->cachedModels(false);
    }

    private function rememberModel(ModelMetadata $meta): void
    {
        $models = $this->cachedModels(false);
        foreach ($models as $index => $item) {
            if (($item['id'] ?? null) === $meta->id) {
                $models[$index] = $meta->toArray();
                Cache::put(self::MODELS_KEY, array_values($models), $this->ttl());
                return;
            }
        }
        $models[] = $meta->toArray();
        Cache::put(self::MODELS_KEY, array_values($models), $this->ttl());
    }

    /**
     * Normalized arrays are stored in the cache; rebuild the few raw keys the
     * normalizer consumes. This avoids storing any secret in the cache.
     *
     * @param array<string, mixed> $item
     * @return array<string, mixed>
     */
    private function hydrateRaw(array $item): array
    {
        return [
            'id' => $item['id'] ?? '',
            'canonical_slug' => $item['canonical_slug'] ?? ($item['id'] ?? ''),
            'name' => $item['name'] ?? ($item['id'] ?? ''),
            'expiration_date' => $item['expiration_date'] ?? null,
            'endpoints' => $item['endpoints'] ?? [],
            'top_provider' => ['max_completion_tokens' => $item['max_completion_tokens'] ?? null],
            'architecture' => [
                'input_modalities' => $item['modalities'] ?? [],
                'output_modalities' => [],
            ],
            'pricing' => [
                'prompt' => $item['prompt_price'] ?? null,
                'completion' => $item['completion_price'] ?? null,
            ],
            'supported_parameters' => $item['supported_parameters'] ?? [],
            'context_length' => $item['context_length'] ?? null,
        ];
    }

    private function ttl(): int
    {
        return max(1, (int) config('ai_safety.catalog.cache_ttl_seconds', 21600));
    }
}
