<?php

namespace App\Services\Ai\Exceptions;

class ModelCatalogException extends \RuntimeException
{
    public function __construct(
        string $message,
        public readonly string $category = 'catalog_unavailable',
        public readonly ?int $status = null,
    ) {
        parent::__construct($message);
    }

    public static function unavailable(string $detail = ''): self
    {
        return new self(
            $detail === '' ? 'AI model catalog is unavailable.' : 'AI model catalog is unavailable: ' . $detail,
        );
    }

    public static function invalidResponse(): self
    {
        return new self('AI model catalog returned an invalid response.', 'invalid_response');
    }

    public static function liveAccessDisabled(): self
    {
        return new self('Live AI model catalog access is not enabled.', 'live_access_disabled');
    }
}
