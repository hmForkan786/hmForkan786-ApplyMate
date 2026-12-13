<?php

namespace App\Services\Ai\ModelCatalog;

/** Declares what a provider adapter can actually express, not what a model might do. */
class ProviderCapabilities
{
    public const JSON_OBJECT = 'json_object';
    public const JSON_SCHEMA = 'json_schema';
    public const STREAMING = 'streaming';
    public const MAX_COMPLETION_TOKENS = 'max_completion_tokens';
    public const TOP_P = 'top_p';
    public const STOP = 'stop';

    /** @param list<string> $capabilities */
    public function __construct(
        public readonly string $provider,
        private readonly array $capabilities,
    ) {}

    public function supports(string $capability): bool
    {
        return in_array($capability, $this->capabilities, true);
    }

    /** @return list<string> */
    public function all(): array
    {
        return $this->capabilities;
    }

    /** @param list<string> $required @return list<string> */
    public function unsupported(array $required): array
    {
        return array_values(array_filter($required, fn ($c) => ! $this->supports($c)));
    }
}
