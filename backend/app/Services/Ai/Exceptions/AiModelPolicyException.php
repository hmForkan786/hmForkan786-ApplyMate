<?php

namespace App\Services\Ai\Exceptions;

/** A fail-closed model-safety decision. Never contains a secret. */
class AiModelPolicyException extends \RuntimeException
{
    public function __construct(
        string $message,
        public readonly string $decision,
        public readonly ?string $model = null,
    ) {
        parent::__construct($message);
    }

    public static function blocked(string $decision, string $reason): self
    {
        return new self('AI request blocked: ' . $reason . '.', $decision);
    }
}
