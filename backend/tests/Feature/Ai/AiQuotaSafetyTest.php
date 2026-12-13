<?php

namespace Tests\Feature\Ai;

use App\Models\AiUsageLog;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\ModelCatalog\AiQuotaService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class AiQuotaSafetyTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        config()->set('ai_safety.policy.enforce', true);
        config()->set('ai_safety.limits.per_request_input_tokens', 40);
        config()->set('ai_safety.limits.per_request_output_tokens', 100);
        config()->set('ai_safety.limits.global_daily_requests', 3);
        config()->set('ai_safety.limits.global_monthly_requests', 100);
        config()->set('ai_safety.limits.user_daily_requests', 2);
    }

    public function test_enforcement_disabled_allows_everything(): void
    {
        config()->set('ai_safety.policy.enforce', false);
        $result = app(AiQuotaService::class)->check(null, new AiRequest(
            messages: [new AiMessage('user', str_repeat('x', 5000))],
        ));
        $this->assertSame(AiQuotaService::ALLOWED, $result['decision']);
    }

    public function test_per_request_token_limits_are_enforced(): void
    {
        $quota = app(AiQuotaService::class);

        $input = $quota->check(null, new AiRequest(
            messages: [new AiMessage('user', str_repeat('x', 500))],
        ));
        $this->assertSame(AiQuotaService::BLOCKED_USAGE_LIMIT, $input['decision']);
        $this->assertSame('per_request_input_token_limit', $input['reason']);

        $output = $quota->check(null, new AiRequest(
            messages: [new AiMessage('user', 'short')],
            maxTokens: 500,
        ));
        $this->assertSame('per_request_output_token_limit', $output['reason']);
    }

    public function test_daily_limit_is_enforced_and_policy_blocks_are_not_counted(): void
    {
        for ($i = 0; $i < 3; $i++) {
            AiUsageLog::create([
                'provider' => 'mock',
                'operation' => 'test',
                'success' => true,
            ]);
        }
        for ($i = 0; $i < 10; $i++) {
            AiUsageLog::create([
                'provider' => 'openrouter',
                'operation' => 'policy_block',
                'success' => false,
                'error_message' => 'BLOCKED_PAID_MODEL',
            ]);
        }

        $result = app(AiQuotaService::class)->check(null);
        $this->assertSame(AiQuotaService::BLOCKED_USAGE_LIMIT, $result['decision']);
        $this->assertSame('global_daily_request_limit', $result['reason']);
    }

    public function test_user_daily_limit_is_enforced(): void
    {
        $user = \App\Models\User::factory()->create();
        for ($i = 0; $i < 2; $i++) {
            AiUsageLog::create([
                'user_id' => $user->id,
                'provider' => 'mock',
                'operation' => 'test',
                'success' => true,
            ]);
        }

        $result = app(AiQuotaService::class)->check($user->id);
        $this->assertSame('user_daily_request_limit', $result['reason']);
    }

    public function test_actual_and_estimated_cost_remain_distinct(): void
    {
        $response = new AiResponse(
            content: 'ok',
            provider: 'openrouter',
            estimatedCost: 0.5,
            actualCost: 0.01,
        );

        $this->assertSame(0.5, $response->estimatedCost);
        $this->assertSame(0.01, $response->actualCost);
        $this->assertNotSame($response->estimatedCost, $response->actualCost);
    }
}
