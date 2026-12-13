<?php

namespace Tests\Feature\Ai;

use App\Services\Ai\AiProviderFactory;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\Exceptions\AiParameterException;
use App\Services\Ai\ModelCatalog\AiParameterNormalizer;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class AiParameterCompatibilityTest extends TestCase
{
    use RefreshDatabase;

    private function request(): AiRequest
    {
        return new AiRequest(messages: [new AiMessage('user', 'Short synthetic request.')]);
    }

    public function test_openrouter_uses_max_completion_tokens(): void
    {
        $request = new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            maxTokens: 512,
            maxCompletionTokens: 321,
        );
        $params = app(AiParameterNormalizer::class)->normalize('openrouter', $request);

        $this->assertSame(321, $params['max_completion_tokens']);
        $this->assertArrayNotHasKey('max_tokens', $params);
    }

    public function test_json_schema_sets_require_parameters_for_openrouter(): void
    {
        $request = new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            responseSchema: ['title' => 'job_analysis', 'type' => 'object', 'properties' => []],
            requiredCapabilities: ['json_schema'],
        );
        $params = app(AiParameterNormalizer::class)->normalize('openrouter', $request);

        $this->assertSame('json_schema', $params['response_format']['type']);
        $this->assertTrue($params['response_format']['json_schema']['strict']);
        $this->assertTrue($params['provider']['require_parameters']);
        $this->assertSame('job_analysis', $params['response_format']['json_schema']['name']);
    }

    public function test_legacy_json_mode_still_works(): void
    {
        $params = app(AiParameterNormalizer::class)->normalize('openrouter', new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            jsonMode: true,
        ));

        $this->assertSame(['type' => 'json_object'], $params['response_format']);
    }

    public function test_unsupported_required_capability_is_rejected(): void
    {
        $request = new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            requiredCapabilities: ['json_schema'],
        );

        try {
            app(AiParameterNormalizer::class)->normalize('ollama', $request);
            $this->fail('Expected an unsupported capability failure.');
        } catch (AiParameterException $e) {
            $this->assertSame('ollama', $e->provider);
            $this->assertContains('json_schema', $e->unsupported);
        }
    }

    public function test_openrouter_adapter_sends_documented_parameters(): void
    {
        Http::fake([
            'openrouter.ai/api/v1/chat/completions' => Http::response([
                'id' => 'gen-123',
                'choices' => [[
                    'message' => ['content' => '{"ok":true}'],
                    'finish_reason' => 'stop',
                ]],
                'model' => 'example/flash:free',
                'usage' => [
                    'prompt_tokens' => 4,
                    'completion_tokens' => 2,
                    'total_tokens' => 6,
                    'cost' => 0.0,
                ],
            ], 200),
        ]);

        $provider = AiProviderFactory::make('openrouter', [
            'api_key' => 'synthetic-key',
            'model' => 'example/flash:free',
        ]);
        $response = $provider->chat(new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            responseSchema: ['title' => 'result', 'type' => 'object'],
            requiredCapabilities: ['json_schema'],
            maxCompletionTokens: 256,
        ));

        $this->assertSame('gen-123', $response->responseId);
        $this->assertSame('stop', $response->finishReason);
        $this->assertSame(0.0, $response->actualCost);
        Http::assertSent(function ($request) {
            $body = json_decode($request->body(), true);

            return $body['model'] === 'example/flash:free'
                && $body['max_completion_tokens'] === 256
                && $body['response_format']['type'] === 'json_schema'
                && $body['provider']['require_parameters'] === true
                && ! isset($body['max_tokens']);
        });
    }

    public function test_local_adapter_uses_num_predict_and_never_downloads(): void
    {
        Http::fake([
            '127.0.0.1:11434/api/tags' => Http::response(['models' => [['name' => 'llama3']]], 200),
            '127.0.0.1:11434/api/chat' => Http::response([
                'message' => ['content' => 'local answer'],
                'model' => 'llama3',
                'prompt_eval_count' => 3,
                'eval_count' => 2,
            ], 200),
        ]);

        $provider = AiProviderFactory::make('ollama', [
            'base_url' => 'http://127.0.0.1:11434',
            'model' => 'llama3',
        ]);
        $response = $provider->chat(new AiRequest(
            messages: [new AiMessage('user', 'hello')],
            maxCompletionTokens: 64,
        ));

        $this->assertSame('local answer', $response->content);
        Http::assertSent(fn ($request) => str_contains($request->url(), '/api/chat')
            && json_decode($request->body(), true)['options']['num_predict'] === 64);
    }
}
