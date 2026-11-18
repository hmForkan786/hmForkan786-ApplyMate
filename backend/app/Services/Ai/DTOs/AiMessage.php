<?php

namespace App\Services\Ai\DTOs;

class AiMessage
{
    public function __construct(
        public string $role,
        public string $content,
    ) {}

    public function toArray(): array
    {
        return ['role' => $this->role, 'content' => $this->content];
    }
}
