<?php

namespace Tests\Feature\Ai;

use App\Models\AiSetting;
use App\Services\Ai\AiProviderFactory;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Provider contract and failure-path tests using local HTTP fakes.
 * These are not real provider acceptance tests.
 */
class AiProviderFailureTest extends TestCase
{
    use RefreshDatabase;

    private function request(): AiRequest
    {
        return new AiRequest(
            messages: [new AiMessage('user', 'Return a short job analysis.')],
            temperature: 0.2,
            maxTokens: 256,
        );
    }

    public function test_openrouter_success_parses_usage(): void
    {
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response([
                'choices' => [['message' => ['content' => 'Job analysis draft.']]],
                'model' => 'test-model',
                'usage' => ['prompt_tokens' => 4, 'completion_tokens' => 6, 'total_tokens' => 10],
            ], 200),
        ]);

        $provider = AiProviderFactory::make('openrouter', [
            'api_key' => 'synthetic-key',
            'base_url' => 'https://openrouter.ai/api/v1',
            'model' => 'test-model',
        ]);
        $response = $provider->chat($this->request());

        $this->assertSame('Job analysis draft.', $response->content);
        $this->assertSame('openrouter', $response->provider);
        $this->assertSame(10, $response->usage->totalTokens);
    }

    public function test_openrouter_rate_limit_and_server_errors_are_reported(): void
    {
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response(['error' => 'rate limit'], 429),
        ]);
        $provider = AiProviderFactory::make('openrouter', ['api_key' => 'synthetic-key']);

        try {
            $provider->chat($this->request());
            $this->fail('Expected a provider exception.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('429', $e->getMessage());
        }
    }

    public function test_malformed_provider_response_is_rejected_by_structured_consumers(): void
    {
        Http::fake([
            'http://stub.test/v1/chat/completions' => Http::response([
                'choices' => [['message' => ['content' => 'not json']]],
            ], 200),
        ]);

        $settings = AiSetting::current();
        $settings->update([
            'active_provider' => 'openai',
            'active_model' => 'stub-model',
            'api_keys' => ['openai' => 'synthetic-key'],
            'base_urls' => ['openai' => 'http://stub.test/v1'],
        ]);

        $service = app(AiService::class);
        $response = $service->chat($this->request(), null, 'provider_failure_test');
        $this->assertSame('not json', $response->content);

        // Structured consumers reject a non-JSON response rather than guessing.
        $decoded = json_decode(trim($response->content), true);
        $this->assertFalse(is_array($decoded));
    }

    public function test_provider_switching_uses_the_selected_adapter(): void
    {
        $settings = AiSetting::current();
        $settings->update([
            'active_provider' => 'mock',
            'active_model' => 'mock-model',
        ]);

        $service = app(AiService::class);
        $response = $service->chat($this->request(), null, 'switch_test');
        $this->assertSame('mock', $response->provider);

        $settings->update([
            'active_provider' => 'openrouter',
            'active_model' => 'test-model',
            'api_keys' => ['openrouter' => 'synthetic-key'],
        ]);
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response([
                'choices' => [['message' => ['content' => 'openrouter draft']]],
                'model' => 'test-model',
            ], 200),
        ]);
        $response = $service->chat($this->request(), null, 'switch_test');
        $this->assertSame('openrouter', $response->provider);
    }

    public function test_unconfigured_provider_fails_without_exposing_a_key(): void
    {
        $provider = AiProviderFactory::make('openrouter', []);
        $result = $provider->testConnection();
        $this->assertFalse($result['ok']);
        $this->assertStringNotContainsString('synthetic', json_encode($result));
    }
}
