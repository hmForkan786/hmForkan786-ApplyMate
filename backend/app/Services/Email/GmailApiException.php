<?php

namespace App\Services\Email;

use RuntimeException;

class GmailApiException extends RuntimeException
{
    public function __construct(
        string $message,
        public readonly int $status = 0,
        public readonly string $reason = 'request_failed',
    ) {
        parent::__construct($message);
    }

    public function isRateLimited(): bool
    {
        return $this->status === 429;
    }

    public function isAuthorizationFailure(): bool
    {
        return in_array($this->status, [401, 403], true);
    }
}
