<?php

namespace App\Services\Ai\Contracts;

use App\Services\Ai\DTOs\AiRequest;
use App\Services\Ai\DTOs\AiResponse;

interface AiProvider
{
    public function name(): string;

    public function displayName(): string;

    public function requiresApiKey(): bool;

    public function configure(array $config): void;

    public function chat(AiRequest $request): AiResponse;

    /**
     * @return array{ok:bool,message:string}
     */
    public function testConnection(): array;
}
