<?php

namespace Tests\Feature\Ai;

use App\Services\Ai\Usage\AiCostRecord;
use App\Services\Ai\Usage\AiIdempotency;
use App\Services\Ai\Usage\AiRequestState;
use Tests\TestCase;

/**
 * Schema-independent preparation for Priority 3.2.
 * No migration is required for these tests; no live provider is contacted.
 */
class UsageIntegrityPreparationTest extends TestCase
{
    public function test_valid_lifecycle_path(): void
    {
        $path = [
            AiRequestState::PENDING,
            AiRequestState::RESERVED,
            AiRequestState::DISPATCHING,
            AiRequestState::SUCCEEDED,
            AiRequestState::SETTLED,
        ];
        foreach (array_slice($path, 0, -1) as $index => $state) {
            $this->assertTrue(AiRequestState::canTransition($state, $path[$index + 1]));
        }
        $this->assertTrue(AiRequestState::isTerminal(AiRequestState::SETTLED));
    }

    public function test_settlement_before_dispatch_is_rejected(): void
    {
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::PENDING, AiRequestState::SETTLED));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::RESERVED, AiRequestState::SETTLED));
        $this->expectException(\InvalidArgumentException::class);
        AiRequestState::assertTransition(AiRequestState::RESERVED, AiRequestState::SETTLED);
    }

    public function test_duplicate_settlement_and_release_of_settled_are_rejected(): void
    {
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::SETTLED, AiRequestState::SETTLED));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::SETTLED, AiRequestState::RELEASED));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::RELEASED, AiRequestState::SETTLED));
    }

    public function test_uncertain_outcome_and_safe_predispatch_paths_are_explicit(): void
    {
        // Pre-dispatch release/expiry are safe only from RESERVED.
        $this->assertTrue(AiRequestState::canTransition(AiRequestState::RESERVED, AiRequestState::EXPIRED));
        $this->assertTrue(AiRequestState::canTransition(AiRequestState::RESERVED, AiRequestState::RELEASED));
        // After dispatch, neither release nor expiry is ever permitted.
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::DISPATCHING, AiRequestState::EXPIRED));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::DISPATCHING, AiRequestState::RELEASED));
        // Uncertainty is explicit and only resolvable by reconciliation to SETTLED.
        $this->assertTrue(AiRequestState::canTransition(AiRequestState::DISPATCHING, AiRequestState::UNKNOWN_OUTCOME));
        $this->assertTrue(AiRequestState::canTransition(AiRequestState::UNKNOWN_OUTCOME, AiRequestState::SETTLED));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::UNKNOWN_OUTCOME, AiRequestState::DISPATCHING));
        $this->assertFalse(AiRequestState::canTransition(AiRequestState::UNKNOWN_OUTCOME, AiRequestState::FAILED));
    }

    public function test_provider_reported_cost_is_preserved_exactly(): void
    {
        $record = AiCostRecord::fromProvider(0.00012345, 0.5, 'USD');
        $this->assertSame(AiCostRecord::PROVIDER_REPORTED, $record->source);
        $this->assertSame(0.00012345, $record->actualCost);
        $this->assertSame(0.5, $record->estimatedCost);
        $this->assertSame('USD', $record->currency);
    }

    public function test_missing_cost_is_unknown_never_zero(): void
    {
        $record = AiCostRecord::fromProvider(null, null);
        $this->assertSame(AiCostRecord::UNKNOWN, $record->source);
        $this->assertTrue($record->isUnknown());
        $this->assertNull($record->actualCost);
        $this->assertNull($record->estimatedCost);
        $this->assertNull($record->currency);
        $this->assertNotSame(0.0, $record->actualCost);
    }

    public function test_estimated_cost_is_not_presented_as_actual(): void
    {
        $record = AiCostRecord::fromProvider(null, 0.25);
        $this->assertSame(AiCostRecord::ESTIMATED, $record->source);
        $this->assertNull($record->actualCost);
        $this->assertSame(0.25, $record->estimatedCost);
        $this->assertNull($record->currency);
    }

    public function test_idempotency_hash_is_deterministic_and_never_contains_raw_key(): void
    {
        config()->set('app.key', 'synthetic-test-key');
        $a = AiIdempotency::hash(7, 'resume_analysis', 'raw-client-key-1234');
        $b = AiIdempotency::hash(7, 'resume_analysis', 'raw-client-key-1234');

        $this->assertSame($a, $b);
        $this->assertSame(64, strlen($a));
        $this->assertStringNotContainsString('raw-client-key-1234', $a);
        $this->assertNotSame($a, AiIdempotency::hash(8, 'resume_analysis', 'raw-client-key-1234'));
        $this->assertNotSame($a, AiIdempotency::hash(7, 'cover_letter', 'raw-client-key-1234'));
    }

    public function test_empty_idempotency_key_is_rejected(): void
    {
        config()->set('app.key', 'synthetic-test-key');
        $this->expectException(\InvalidArgumentException::class);
        AiIdempotency::hash(1, 'chat', '');
    }

    public function test_concurrent_reservation_is_blocked_pending_migration(): void
    {
        $this->markTestSkipped(
            'Requires owner-approved ai_quota_reservations / ai_quota_counters migration '
            . '(see ApplyMate-Priority-3.2-Database-Migration-Proposal.md).'
        );
    }

    public function test_mariadb_concurrent_limit_enforcement_is_blocked_pending_isolated_database(): void
    {
        $this->markTestSkipped(
            'MariaDB row-lock concurrency proof requires an approved isolated database; '
            . 'port 3306 and protected runtimes are excluded.'
        );
    }
}
