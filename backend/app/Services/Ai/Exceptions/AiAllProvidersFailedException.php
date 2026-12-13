<?php

namespace App\Services\Ai\Exceptions;

/** Raised when the primary and the eligible fallback both failed. */
class AiAllProvidersFailedException extends \RuntimeException
{
    /**
     * @param list<array{provider:string,category:string,message:string}> $attempts
     */
    public function __construct(public readonly array $attempts)
    {
        $summary = implode('; ', array_map(
            fn (array $attempt): string => $attempt['provider'] . ' (' . $attempt['category'] . ')',
            $attempts,
        ));

        parent::__construct('All configured AI providers failed: ' . $summary . '.');
    }
}
