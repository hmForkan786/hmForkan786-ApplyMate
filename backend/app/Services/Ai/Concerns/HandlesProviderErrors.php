<?php

namespace App\Services\Ai\Concerns;

use App\Services\Ai\Exceptions\AiProviderException;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Http\Client\Response;

/** Normalizes HTTP and transport failures across real AI providers. */
trait HandlesProviderErrors
{
    /** @return never */
    protected function throwForResponse(Response $response, string $provider): void
    {
        $status = $response->status();

        if ($response->successful()) {
            return;
        }

        // Authentication and configuration problems must be visible, never
        // hidden behind a silent provider switch.
        if (in_array($status, [401, 403], true)) {
            throw AiProviderException::authentication($provider, $status);
        }
        if ($status === 429) {
            throw AiProviderException::rateLimit($provider);
        }
        if (in_array($status, [400, 404, 422], true)) {
            throw AiProviderException::configuration($provider, $status);
        }
        if ($status === 408 || $status === 504) {
            throw AiProviderException::timeout($provider);
        }
        if ($status >= 500) {
            throw AiProviderException::server($provider, $status);
        }

        throw AiProviderException::unknown($provider, $status);
    }

    /** @return never */
    protected function throwForConnection(ConnectionException $e, string $provider): void
    {
        $message = strtolower($e->getMessage());

        if (str_contains($message, 'timed out') || str_contains($message, 'timeout')) {
            throw AiProviderException::timeout($provider);
        }

        throw AiProviderException::connection($provider);
    }

    protected function timeoutSeconds(): int
    {
        return max(1, (int) config('ai.timeout', 60));
    }

    protected function connectTimeoutSeconds(): int
    {
        return max(1, (int) config('ai.connect_timeout', 10));
    }
}
