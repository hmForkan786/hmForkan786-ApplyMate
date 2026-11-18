<?php

namespace App\Services\Ai\DTOs;

class AiUsage
{
    public function __construct(
        public ?int $promptTokens = null,
        public ?int $completionTokens = null,
        public ?int $totalTokens = null,
    ) {}
}

class AiResponse
{
    public function __construct(
        public string $content,
        public string $provider,
        public ?string $model = null,
        public ?AiUsage $usage = null,
        public ?float $estimatedCost = null,
    ) {}
}
