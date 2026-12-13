<?php

namespace App\Services\Ai\DTOs;

class AiRequest
{
    /**
     * @param AiMessage[] $messages
     * @param list<string> $requiredCapabilities
     * @param array<string, mixed>|null $responseSchema
     * @param list<string>|null $stop
     */
    public function __construct(
        public array $messages,
        public ?string $model = null,
        public float $temperature = 0.7,
        public int $maxTokens = 1024,
        public bool $jsonMode = false,
        public ?int $maxCompletionTokens = null,
        public ?string $responseFormat = null,
        public ?array $responseSchema = null,
        public ?float $topP = null,
        public ?array $stop = null,
        public bool $stream = false,
        public array $requiredCapabilities = [],
        public ?string $idempotencyKey = null,
    ) {}
}
