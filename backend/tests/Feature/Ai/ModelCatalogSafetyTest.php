<?php

namespace Tests\Feature\Ai;

use App\Services\Ai\ModelCatalog\ModelCatalogService;
use App\Services\Ai\ModelCatalog\ModelEligibilityService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/** Catalog metadata is faked locally; no live OpenRouter request is made. */
class ModelCatalogSafetyTest extends TestCase
{
    use RefreshDatabase;

    private function freeModel(): array
    {
        return [
            'id' => 'example/flash:free',
            'canonical_slug' => 'example/flash',
            'name' => 'Example Flash (free)',
            'context_length' => 128000,
            'expiration_date' => null,
            'architecture' => [
                'input_modalities' => ['text'],
                'output_modalities' => ['text'],
            ],
            'pricing' => ['prompt' => '0', 'completion' => '0'],
            'supported_parameters' => ['temperature', 'response_format', 'max_completion_tokens'],
            'top_provider' => ['max_completion_tokens' => 8192],
            'endpoints' => ['https://example.test/v1/chat/completions'],
        ];
    }

    private function paidModel(): array
    {
        return array_merge($this->freeModel(), [
            'id' => 'example/pro',
            'name' => 'Example Pro',
            'pricing' => ['prompt' => '0.000001', 'completion' => '0.000002'],
        ]);
    }

    private function unknownPricingModel(): array
    {
        $model = $this->freeModel();
        $model['id'] = 'example/unknown';
        unset($model['pricing']);

        return $model;
    }

    private function deprecatedModel(): array
    {
        return array_merge($this->freeModel(), [
            'id' => 'example/old:free',
            'expiration_date' => '2020-01-01T00:00:00.000Z',
        ]);
    }

    private function enableCatalog(): void
    {
        config()->set('ai_safety.catalog.live_enabled', true);
        Cache::flush();
    }

    public function test_catalog_response_is_normalized_and_classified(): void
    {
        $this->enableCatalog();
        Http::fake([
            'openrouter.ai/api/v1/models' => Http::response(['data' => [
                $this->freeModel(),
                $this->paidModel(),
                $this->unknownPricingModel(),
                $this->deprecatedModel(),
            ]], 200),
        ]);

        $models = app(ModelCatalogService::class)->models();
        $byId = collect($models)->keyBy('id');

        $this->assertCount(4, $models);
        $this->assertSame('FREE', $byId->get('example/flash:free')['pricing']);
        $this->assertSame('AVAILABLE', $byId->get('example/flash:free')['availability']);
        $this->assertSame('PAID', $byId->get('example/pro')['pricing']);
        $this->assertSame('UNKNOWN', $byId->get('example/unknown')['pricing']);
        $this->assertSame('DEPRECATED', $byId->get('example/old:free')['availability']);
        $this->assertSame(128000, $byId->get('example/flash:free')['context_length']);
        Http::assertSentCount(1);
    }

    public function test_live_disabled_never_calls_catalog(): void
    {
        config()->set('ai_safety.catalog.live_enabled', false);
        Cache::flush();
        Http::fake();

        $catalog = app(ModelCatalogService::class);
        $this->assertSame([], $catalog->models());
        $this->assertNull($catalog->forModel('example/flash:free'));
        Http::assertNothingSent();
    }

    public function test_free_model_allowed_paid_and_unknown_blocked_when_enforced(): void
    {
        $this->enableCatalog();
        config()->set('ai_safety.policy.enforce', true);
        Http::fake([
            'openrouter.ai/api/v1/models' => Http::response(['data' => [
                $this->freeModel(),
                $this->paidModel(),
                $this->unknownPricingModel(),
                $this->deprecatedModel(),
            ]], 200),
        ]);

        $eligibility = app(ModelEligibilityService::class);
        $this->assertSame(ModelEligibilityService::ALLOWED, $eligibility->decide('openrouter', 'example/flash:free')['decision']);
        $this->assertSame(ModelEligibilityService::BLOCKED_PAID_MODEL, $eligibility->decide('openrouter', 'example/pro')['decision']);
        $this->assertSame(ModelEligibilityService::BLOCKED_UNKNOWN_PRICING, $eligibility->decide('openrouter', 'example/unknown')['decision']);
        $this->assertSame(ModelEligibilityService::BLOCKED_UNAVAILABLE_MODEL, $eligibility->decide('openrouter', 'example/old:free')['decision']);
        $this->assertSame(ModelEligibilityService::BLOCKED_UNAVAILABLE_MODEL, $eligibility->decide('openrouter', 'example/removed:free')['decision']);
    }

    public function test_unsupported_capability_is_blocked(): void
    {
        $this->enableCatalog();
        config()->set('ai_safety.policy.enforce', true);
        Http::fake([
            'openrouter.ai/api/v1/models' => Http::response(['data' => [$this->freeModel()]], 200),
        ]);

        $request = new \App\Services\Ai\DTOs\AiRequest(
            messages: [new \App\Services\Ai\DTOs\AiMessage('user', 'hello')],
            requiredCapabilities: ['tools'],
        );
        $decision = app(ModelEligibilityService::class)
            ->decide('openrouter', 'example/flash:free', $request);

        $this->assertSame(ModelEligibilityService::BLOCKED_UNSUPPORTED_CAPABILITY, $decision['decision']);
        $this->assertStringContainsString('tools', (string) $decision['reason']);
    }

    public function test_openai_is_blocked_when_enforcement_is_active(): void
    {
        config()->set('ai_safety.policy.enforce', true);
        config()->set('ai_safety.policy.openai_enabled', false);

        $decision = app(ModelEligibilityService::class)->decide('openai', 'gpt-4o-mini');
        $this->assertSame(ModelEligibilityService::BLOCKED_PROVIDER_DISABLED, $decision['decision']);
    }

    public function test_stale_metadata_can_never_authorize_a_model(): void
    {
        $this->enableCatalog();
        config()->set('ai_safety.policy.enforce', true);
        Http::fake([
            'openrouter.ai/api/v1/models' => Http::sequence()
                ->push(['data' => [$this->freeModel()]], 200)
                ->push(['error' => 'catalog down'], 503),
        ]);

        $catalog = app(ModelCatalogService::class);
        $this->assertTrue($catalog->refresh()['ok']);
        $failed = $catalog->refresh();
        $this->assertFalse($failed['ok']);
        $this->assertTrue($catalog->isStale());

        $decision = app(ModelEligibilityService::class)->decide('openrouter', 'example/flash:free');
        $this->assertSame(ModelEligibilityService::BLOCKED_UNKNOWN_PRICING, $decision['decision']);
    }

    public function test_local_fallback_is_not_blocked_by_openrouter_catalog(): void
    {
        config()->set('ai_safety.policy.enforce', true);
        config()->set('ai_safety.catalog.live_enabled', false);
        Cache::flush();

        $decision = app(ModelEligibilityService::class)->decide('ollama', 'llama3');
        $this->assertSame(ModelEligibilityService::ALLOWED, $decision['decision']);

        $decision = app(ModelEligibilityService::class)->decide('mock', 'mock-model');
        $this->assertSame(ModelEligibilityService::ALLOWED, $decision['decision']);
    }

    public function test_enforcement_disabled_preserves_existing_behavior(): void
    {
        config()->set('ai_safety.policy.enforce', false);
        config()->set('ai_safety.catalog.live_enabled', false);
        Cache::flush();

        $decision = app(ModelEligibilityService::class)->decide('openrouter', 'example/anything');
        $this->assertSame(ModelEligibilityService::ALLOWED, $decision['decision']);
        $this->assertSame('catalog_enforcement_not_enabled', $decision['reason']);
    }
}
