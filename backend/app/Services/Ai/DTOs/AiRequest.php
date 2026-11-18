<?php

namespace App\Services\Ai\DTOs;

class AiRequest
{
    /**
     * @param AiMessage[] $messages
     */
    public function __construct(
        public array $messages,
        public ?string $model = null,
        public float $temperature = 0.7,
        public int $maxTokens = 1024,
        public bool $jsonMode = false,
    ) {}
}
