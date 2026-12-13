<?php

namespace Tests\Feature\Ai;

use App\Models\AiSetting;
use App\Services\Ai\AiProviderFactory;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\Exceptions\AiAllProvidersFailedException;
use App\Services\Ai\Exceptions\AiProviderException;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Automated provider contract, fallback and safety tests. All HTTP responses
 * are local fakes; these are not live provider acceptance tests.
 */
class AiProviderIntegrationTest extends TestCase
{
    use RefreshDatabase;

    private function request(): AiRequest
    {
        return new AiRequest(
            messages: [new AiMessage('user', 'Short synthetic job analysis.')],
            temperature: 0.2,
            maxTokens: 256,
        );
    }

    private function settings(string $primary, ?string $fallback, string $key = 'synthetic-key'): AiSetting
    {
        $settings = AiSetting::current();
        $settings->update([
            'active_provider' => $primary,
            'active_model' => $primary === 'openrouter' ? 'openai/gpt-4o-mini' : 'gpt-4o-mini',
            'fallback_provider' => $fallback,
            'api_keys' => [$primary => $key],
            'base_urls' => [],
        ]);

        return $settings;
    }

    private function assertRequestCount(int $expected): void
    {
        $recorded = [];
        foreach (Http::recorded() as $pair) {
            $recorded[] = $pair[0]->method() . ' ' . $pair[0]->url();
        }

        $this->assertCount($expected, $recorded, implode("\n", $recorded));
    }

    public function test_openrouter_is_default_and_unknown_provider_is_rejected(): void
    {
        $settings = AiSetting::current();

        $this->assertSame('openrouter', $settings->active_provider);
        $this->assertSame('openai/gpt-4o-mini', $settings->active_model);
        $this->assertSame('ollama', $settings->fallbackProvider());

        $this->expectException(\InvalidArgumentException::class);
        AiProviderFactory::make('unknown-provider');
    }

    public function test_openrouter_sends_bearer_header_and_parses_usage(): void
    {
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response([
                'choices' => [['message' => ['content' => 'Real-shaped analysis.']]],
                'model' => 'openai/gpt-4o-mini',
                'usage' => ['prompt_tokens' => 12, 'completion_tokens' => 8, 'total_tokens' => 20],
            ], 200),
        ]);

        $provider = AiProviderFactory::make('openrouter', [
            'api_key' => 'synthetic-key',
            'model' => 'openai/gpt-4o-mini',
        ]);
        $response = $provider->chat($this->request());

        $this->assertSame('openrouter', $response->provider);
        $this->assertSame('Real-shaped analysis.', $response->content);
        $this->assertSame(20, $response->usage->totalTokens);
        Http::assertSent(fn ($request) => $request->hasHeader('Authorization', 'Bearer synthetic-key'));
    }

    public function test_invalid_api_key_is_not_fallback_eligible(): void
    {
        $this->settings('openrouter', 'ollama');
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response(['error' => 'invalid key'], 401),
            '127.0.0.1:11434/*' => Http::response(['models' => [['name' => 'llama3']]], 200),
        ]);

        try {
            app(AiService::class)->chat($this->request(), null, 'auth_failure_test');
            $this->fail('Expected an authentication failure.');
        } catch (AiProviderException $e) {
            $this->assertSame('authentication', $e->category);
            $this->assertFalse($e->fallbackEligible);
            $this->assertStringNotContainsString('synthetic-key', $e->getMessage());
        }

        // No fallback request and no retry of the same provider.
        $this->assertRequestCount(1);
    }

    public function test_rate_limit_falls_back_to_local_ai_once(): void
    {
        $this->settings('openrouter', 'ollama');
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response(['error' => 'rate limit'], 429),
            '127.0.0.1:11434/api/tags' => Http::response(['models' => [['name' => 'llama3']]], 200),
            '127.0.0.1:11434/api/chat' => Http::response([
                'message' => ['content' => 'Local fallback answer.'],
                'model' => 'llama3',
                'prompt_eval_count' => 9,
                'eval_count' => 4,
            ], 200),
        ]);

        $response = app(AiService::class)->chat($this->request(), null, 'fallback_test');

        $this->assertSame('ollama', $response->provider);
        $this->assertSame('Local fallback answer.', $response->content);
        $this->assertSame(13, $response->usage->totalTokens);
        $this->assertRequestCount(3);

        $this->assertDatabaseHas('ai_usage_logs', [
            'provider' => 'openrouter',
            'success' => false,
            'operation' => 'fallback_test',
        ]);
        $this->assertDatabaseHas('ai_usage_logs', [
            'provider' => 'ollama',
            'success' => true,
            'operation' => 'fallback_test',
        ]);
    }

    public function test_timeout_is_eligible_for_fallback(): void
    {
        $this->settings('openrouter', 'ollama');
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::failedConnection('cURL error 28: Operation timed out after 60000 milliseconds'),
            '127.0.0.1:11434/api/tags' => Http::response(['models' => [['name' => 'llama3']]], 200),
            '127.0.0.1:11434/api/chat' => Http::response([
                'message' => ['content' => 'After timeout.'],
                'model' => 'llama3',
            ], 200),
        ]);

        $response = app(AiService::class)->chat($this->request(), null, 'timeout_test');

        $this->assertSame('ollama', $response->provider);
        $this->assertRequestCount(3);
    }

    public function test_all_providers_unavailable_returns_a_graceful_error(): void
    {
        $this->settings('openrouter', 'ollama');
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response(['error' => 'unavailable'], 503),
            '127.0.0.1:11434/*' => Http::failedConnection('cURL error 7: Failed to connect'),
        ]);

        try {
            app(AiService::class)->chat($this->request(), null, 'all_failed_test');
            $this->fail('Expected all providers to fail.');
        } catch (AiAllProvidersFailedException $e) {
            $this->assertStringContainsString('openrouter', $e->getMessage());
            $this->assertStringContainsString('ollama', $e->getMessage());
            $this->assertStringNotContainsString('synthetic-key', $e->getMessage());
            $this->assertCount(2, $e->attempts);
        }
    }

    public function test_local_provider_verifies_model_without_downloading_it(): void
    {
        $provider = AiProviderFactory::make('ollama', [
            'base_url' => 'http://127.0.0.1:11434',
            'model' => 'llama3',
        ]);
        Http::fake([
            '127.0.0.1:11434/api/tags' => Http::response(['models' => [['name' => 'other-model']]], 200),
            '127.0.0.1:11434/api/chat' => Http::response(['message' => ['content' => 'unexpected']], 200),
        ]);

        $result = $provider->testConnection();
        $this->assertFalse($result['ok']);
        $this->assertStringContainsString('not installed', $result['message']);
        $this->assertStringContainsString('No model was downloaded', $result['message']);

        try {
            $provider->chat($this->request());
            $this->fail('Expected a configuration failure.');
        } catch (AiProviderException $e) {
            $this->assertSame('configuration', $e->category);
        }

        // Only the tags check was made; generation was never attempted.
        $this->assertRequestCount(1);
    }

    public function test_openai_optional_adapter_uses_supplied_credentials(): void
    {
        Http::fake([
            'stub.test/v1/chat/completions' => Http::response([
                'choices' => [['message' => ['content' => 'OpenAI-shaped answer.']]],
                'model' => 'stub-model',
                'usage' => ['prompt_tokens' => 3, 'completion_tokens' => 2, 'total_tokens' => 5],
            ], 200),
        ]);

        $provider = AiProviderFactory::make('openai', [
            'api_key' => 'synthetic-key',
            'base_url' => 'http://stub.test/v1',
            'model' => 'stub-model',
        ]);
        $response = $provider->chat($this->request());

        $this->assertSame('openai', $response->provider);
        $this->assertSame(5, $response->usage->totalTokens);
        Http::assertSent(fn ($request) => $request->hasHeader('Authorization', 'Bearer synthetic-key'));

        $unconfigured = AiProviderFactory::make('openai', []);
        $result = $unconfigured->testConnection();
        $this->assertFalse($result['ok']);
        $this->assertStringNotContainsString('synthetic', json_encode($result));
    }

    public function test_provider_configuration_persists_after_reload(): void
    {
        $this->settings('openai', 'ollama');
        AiSetting::current()->update(['temperature' => 0.33, 'max_tokens' => 321]);

        $reloaded = AiSetting::query()->findOrFail(1);

        $this->assertSame('openai', $reloaded->active_provider);
        $this->assertSame('ollama', $reloaded->fallbackProvider());
        $this->assertSame(0.33, (float) $reloaded->temperature);
        $this->assertSame(321, (int) $reloaded->max_tokens);
        $this->assertSame('synthetic-key', $reloaded->apiKeyFor('openai'));
    }
}
