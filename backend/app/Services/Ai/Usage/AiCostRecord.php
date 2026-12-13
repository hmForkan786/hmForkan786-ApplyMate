<?php

namespace App\Services\Ai\Usage;

/**
 * Keeps provider-reported actual cost, local estimate and unknown cost distinct.
 * Missing cost is always UNKNOWN, never zero. Prepared for Priority 3.2F; not
 * wired into persistence until the owner-approved migration exists.
 */
final class AiCostRecord
{
    public const PROVIDER_REPORTED = 'PROVIDER_REPORTED';
    public const ESTIMATED = 'ESTIMATED';
    public const UNKNOWN = 'UNKNOWN';

    private function __construct(
        public readonly ?float $actualCost,
        public readonly ?float $estimatedCost,
        public readonly string $source,
        public readonly ?string $currency,
    ) {}

    public static function fromProvider(
        ?float $actualCost,
        ?float $estimatedCost = null,
        ?string $currency = null,
    ): self {
        if (self::valid($actualCost)) {
            return new self($actualCost, self::valid($estimatedCost) ? $estimatedCost : null, self::PROVIDER_REPORTED, $currency);
        }
        if (self::valid($estimatedCost)) {
            return new self(null, $estimatedCost, self::ESTIMATED, null);
        }

        // Never fabricate zero or a currency.
        return new self(null, null, self::UNKNOWN, null);
    }

    public function isUnknown(): bool
    {
        return $this->source === self::UNKNOWN;
    }

    /** @return array<string, mixed> */
    public function toArray(): array
    {
        return [
            'actual_cost' => $this->actualCost,
            'estimated_cost' => $this->estimatedCost,
            'cost_source' => $this->source,
            'currency' => $this->currency,
        ];
    }

    private static function valid(?float $value): bool
    {
        return $value !== null && is_finite($value) && $value >= 0;
    }
}
