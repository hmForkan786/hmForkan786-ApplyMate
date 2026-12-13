<?php

namespace App\Services\Ai\DTOs;

class AiUsage
{
    public function __construct(
        public ?int $promptTokens = null,
        public ?int $completionTokens = null,
        public ?int $totalTokens = null,
        public ?int $cachedTokens = null,
    ) {}
}

class AiResponse
{
    /**
     * `actualCost` is the provider-reported cost from usage.cost. It is never
     * a locally computed estimate; `estimatedCost` remains separate.
     */
    public function __construct(
        public string $content,
        public string $provider,
        public ?string $model = null,
        public ?AiUsage $usage = null,
        public ?float $estimatedCost = null,
        public ?float $actualCost = null,
        public ?string $responseId = null,
        public ?string $finishReason = null,
    ) {}
}
