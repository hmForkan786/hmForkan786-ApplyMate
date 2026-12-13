<?php

namespace App\Services\Ai\ModelCatalog;

use App\Models\AiUsageLog;
use App\Services\Ai\DTOs\AiRequest;

/**
 * Read-based quota checks over the existing ai_usage_logs table.
 *
 * NOTE: true atomic reservation (reserve -> settle/release) requires an
 * additional table/column and is BLOCKED pending owner-approved migration.
 * This implementation is concurrency-safe only to the extent that a short
 * cache lock serializes checks inside one application instance.
 */
class AiQuotaService
{
    public const ALLOWED = 'ALLOWED';
    public const BLOCKED_USAGE_LIMIT = 'BLOCKED_USAGE_LIMIT';

    /** @return array{decision:string,reason:?string} */
    public function check(?int $userId, ?AiRequest $request = null): array
    {
        if (! (bool) config('ai_safety.policy.enforce', false)) {
            return ['decision' => self::ALLOWED, 'reason' => null];
        }

        $check = fn () => $this->evaluate($userId, $request);
        try {
            return \Illuminate\Support\Facades\Cache::lock('ai-quota-check', 5)->block(5, $check)
                ?? $check();
        } catch (\Throwable) {
            // A lock backend failure must not silently disable quota checks.
            return $check();
        }
    }

    /** @return array{decision:string,reason:?string} */
    private function evaluate(?int $userId, ?AiRequest $request): array
    {
        if ($request !== null) {
            $inputChars = 0;
            foreach ($request->messages as $message) {
                $inputChars += mb_strlen((string) $message->content);
            }
            $estimatedInputTokens = (int) ceil($inputChars / 4);
            $requestedOutputTokens = $request->maxCompletionTokens ?? $request->maxTokens;

            $maxInput = (int) config('ai_safety.limits.per_request_input_tokens', 12000);
            $maxOutput = (int) config('ai_safety.limits.per_request_output_tokens', 4096);
            if ($estimatedInputTokens > $maxInput) {
                return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'per_request_input_token_limit'];
            }
            if ($requestedOutputTokens > $maxOutput) {
                return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'per_request_output_token_limit'];
            }
        }

        $globalDaily = (int) config('ai_safety.limits.global_daily_requests', 200);
        $globalMonthly = (int) config('ai_safety.limits.global_monthly_requests', 4000);
        $userDaily = (int) config('ai_safety.limits.user_daily_requests', 50);
        $userMonthly = (int) config('ai_safety.limits.user_monthly_requests', 1000);

        $counted = fn () => AiUsageLog::where('operation', '!=', 'policy_block');
        if ($counted()->where('created_at', '>=', now()->startOfDay())->count() >= $globalDaily) {
            return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'global_daily_request_limit'];
        }
        if ($counted()->where('created_at', '>=', now()->startOfMonth())->count() >= $globalMonthly) {
            return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'global_monthly_request_limit'];
        }
        if ($userId !== null) {
            if ($counted()->where('user_id', $userId)->where('created_at', '>=', now()->startOfDay())->count() >= $userDaily) {
                return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'user_daily_request_limit'];
            }
            if ($counted()->where('user_id', $userId)->where('created_at', '>=', now()->startOfMonth())->count() >= $userMonthly) {
                return ['decision' => self::BLOCKED_USAGE_LIMIT, 'reason' => 'user_monthly_request_limit'];
            }
        }

        return ['decision' => self::ALLOWED, 'reason' => null];
    }

    /** @return array<string, int> */
    public function snapshot(?int $userId): array
    {
        $counted = fn () => AiUsageLog::where('operation', '!=', 'policy_block');

        return [
            'global_today' => $counted()->where('created_at', '>=', now()->startOfDay())->count(),
            'global_month' => $counted()->where('created_at', '>=', now()->startOfMonth())->count(),
            'user_today' => $userId === null
                ? 0
                : $counted()->where('user_id', $userId)->where('created_at', '>=', now()->startOfDay())->count(),
            'user_month' => $userId === null
                ? 0
                : $counted()->where('user_id', $userId)->where('created_at', '>=', now()->startOfMonth())->count(),
        ];
    }
}
