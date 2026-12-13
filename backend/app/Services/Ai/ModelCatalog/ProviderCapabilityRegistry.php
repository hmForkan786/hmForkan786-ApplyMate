<?php

namespace App\Services\Ai\ModelCatalog;

use App\Services\Ai\Exceptions\AiParameterException;

/** Static adapter-level capability declarations. Model-level checks are separate. */
class ProviderCapabilityRegistry
{
    public function for(string $provider): ProviderCapabilities
    {
        $map = [
            'openrouter' => [
                ProviderCapabilities::JSON_OBJECT,
                ProviderCapabilities::JSON_SCHEMA,
                ProviderCapabilities::STREAMING,
                ProviderCapabilities::MAX_COMPLETION_TOKENS,
                ProviderCapabilities::TOP_P,
                ProviderCapabilities::STOP,
            ],
            'openai' => [
                ProviderCapabilities::JSON_OBJECT,
                ProviderCapabilities::JSON_SCHEMA,
                ProviderCapabilities::STREAMING,
                ProviderCapabilities::MAX_COMPLETION_TOKENS,
                ProviderCapabilities::TOP_P,
                ProviderCapabilities::STOP,
            ],
            'ollama' => [
                ProviderCapabilities::STREAMING,
                ProviderCapabilities::TOP_P,
                ProviderCapabilities::STOP,
            ],
            'mock' => [
                ProviderCapabilities::JSON_OBJECT,
                ProviderCapabilities::JSON_SCHEMA,
                ProviderCapabilities::STREAMING,
                ProviderCapabilities::MAX_COMPLETION_TOKENS,
                ProviderCapabilities::TOP_P,
                ProviderCapabilities::STOP,
            ],
        ];

        if (! isset($map[$provider])) {
            throw AiParameterException::unsupported($provider, ['provider']);
        }

        return new ProviderCapabilities($provider, $map[$provider]);
    }
}
