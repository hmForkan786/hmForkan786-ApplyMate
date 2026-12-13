<?php

namespace App\Services\Ai\Usage;

/**
 * Schema-independent state machine for the future AI request lifecycle.
 *
 * This class is prepared for Priority 3.2C. It is intentionally NOT wired into
 * AiService yet: durable state requires the owner-approved migration described
 * in ApplyMate-Priority-3.2-Database-Migration-Proposal-REV2.md.
 *
 * Transitions match REV2 §6: only RESERVED may expire or be released; once
 * DISPATCHING is entered, release/expiry are forbidden and an uncertain result
 * must be reconciled explicitly through UNKNOWN_OUTCOME.
 */
final class AiRequestState
{
    public const PENDING = 'PENDING';
    public const RESERVED = 'RESERVED';
    public const DISPATCHING = 'DISPATCHING';
    public const SUCCEEDED = 'SUCCEEDED';
    public const FAILED = 'FAILED';
    public const UNKNOWN_OUTCOME = 'UNKNOWN_OUTCOME';
    public const SETTLED = 'SETTLED';
    public const RELEASED = 'RELEASED';
    public const EXPIRED = 'EXPIRED';
    public const CANCELLED = 'CANCELLED';

    private const TRANSITIONS = [
        self::PENDING => [self::RESERVED, self::FAILED, self::CANCELLED],
        // Pre-dispatch only: release and expiry are safe here.
        self::RESERVED => [self::DISPATCHING, self::RELEASED, self::EXPIRED, self::FAILED],
        // Post-dispatch: no automatic release or expiry; uncertainty is explicit.
        self::DISPATCHING => [self::SUCCEEDED, self::FAILED, self::UNKNOWN_OUTCOME],
        self::SUCCEEDED => [self::SETTLED],
        self::UNKNOWN_OUTCOME => [self::SETTLED],
        self::FAILED => [self::SETTLED],
        self::SETTLED => [],
        self::RELEASED => [],
        self::EXPIRED => [],
        self::CANCELLED => [],
    ];

    /** @return list<string> */
    public static function all(): array
    {
        return array_keys(self::TRANSITIONS);
    }

    public static function isTerminal(string $state): bool
    {
        return self::TRANSITIONS[$state] === [];
    }

    public static function canTransition(string $from, string $to): bool
    {
        return in_array($to, self::TRANSITIONS[$from] ?? [], true);
    }

    /** @return never */
    public static function assertTransition(string $from, string $to): void
    {
        if (! self::canTransition($from, $to)) {
            throw new \InvalidArgumentException('Invalid AI request transition: ' . $from . ' -> ' . $to);
        }
    }
}
