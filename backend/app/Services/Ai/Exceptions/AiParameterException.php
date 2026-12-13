<?php

namespace App\Services\Ai\Exceptions;

/** Raised when a request asks a provider for a capability it does not support. */
class AiParameterException extends \RuntimeException
{
    /** @param list<string> $unsupported */
    public function __construct(
        string $message,
        public readonly string $provider,
        public readonly array $unsupported = [],
    ) {
        parent::__construct($message);
    }

    /** @param list<string> $unsupported */
    public static function unsupported(string $provider, array $unsupported): self
    {
        return new self(
            $provider . ' does not support required capabilities: ' . implode(', ', $unsupported) . '.',
            $provider,
            $unsupported,
        );
    }
}
