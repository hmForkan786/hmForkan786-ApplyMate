<?php

namespace App\Services\Ai\Exceptions;

/**
 * A typed provider failure. Messages are user-facing and never include a
 * credential, response body, prompt text or personal data.
 */
class AiProviderException extends \RuntimeException
{
    public function __construct(
        string $message,
        public readonly string $provider,
        public readonly string $category,
        public readonly ?int $status = null,
        public readonly bool $fallbackEligible = false,
    ) {
        parent::__construct($message);
    }

    public static function authentication(string $provider, ?int $status = 401): self
    {
        return new self(
            $provider . ' rejected the configured API key. Check the key in AI settings.',
            $provider,
            'authentication',
            $status,
        );
    }

    public static function configuration(string $provider, ?int $status = null): self
    {
        return new self(
            $provider . ' rejected the model or request configuration. Check the model in AI settings.',
            $provider,
            'configuration',
            $status,
        );
    }

    public static function rateLimit(string $provider): self
    {
        return new self(
            $provider . ' rate limit reached (HTTP 429). Try again later or use the configured fallback provider.',
            $provider,
            'rate_limit',
            429,
            true,
        );
    }

    public static function timeout(string $provider): self
    {
        return new self(
            $provider . ' did not respond in time.',
            $provider,
            'timeout',
            null,
            true,
        );
    }

    public static function connection(string $provider): self
    {
        return new self(
            'Could not connect to ' . $provider . '. Check the provider address and your connection.',
            $provider,
            'connection',
            null,
            true,
        );
    }

    public static function server(string $provider, int $status): self
    {
        return new self(
            $provider . ' is temporarily unavailable (HTTP ' . $status . ').',
            $provider,
            'server',
            $status,
            true,
        );
    }

    public static function unknown(string $provider, int $status): self
    {
        return new self(
            $provider . ' request failed (HTTP ' . $status . ').',
            $provider,
            'unknown',
            $status,
        );
    }
}
