<?php

namespace App\Providers;

use App\Models\AiSetting;
use App\Services\Ai\ModelCatalog\AiParameterNormalizer;
use App\Services\Ai\ModelCatalog\AiQuotaService;
use App\Services\Ai\ModelCatalog\ModelCatalogClient;
use App\Services\Ai\ModelCatalog\ModelCatalogService;
use App\Services\Ai\ModelCatalog\ModelEligibilityService;
use App\Services\Ai\ModelCatalog\ProviderCapabilityRegistry;
use Illuminate\Support\ServiceProvider;

/** Wires the read-only model catalog and safety services into the container. */
class AiSafetyServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singleton(ModelCatalogClient::class, function () {
            $settings = AiSetting::current();

            return new ModelCatalogClient(
                baseUrl: (string) ($settings->baseUrlFor('openrouter')
                    ?: config('ai.providers.openrouter.base_url')),
                // The existing encrypted key may be used for catalog auth only;
                // it is never returned, logged or embedded in a response.
                apiKey: $settings->apiKeyFor('openrouter'),
                timeout: (int) config('ai_safety.catalog.timeout', 20),
                connectTimeout: (int) config('ai_safety.catalog.connect_timeout', 10),
            );
        });

        $this->app->singleton(ProviderCapabilityRegistry::class);
        $this->app->singleton(AiParameterNormalizer::class);
        $this->app->singleton(ModelCatalogService::class);
        $this->app->singleton(AiQuotaService::class);
        $this->app->singleton(ModelEligibilityService::class);
    }
}
