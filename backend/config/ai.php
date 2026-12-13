<?php

return [
    // OpenRouter is the primary/default provider. The mock adapter remains
    // available only when selected explicitly (e.g. in automated tests).
    'default_provider' => env('AI_DEFAULT_PROVIDER', 'openrouter'),

    // Used only when an eligible failure occurs on the primary provider.
    'default_fallback_provider' => env('AI_FALLBACK_PROVIDER', 'ollama'),

    'timeout' => (int) env('AI_TIMEOUT', 60),
    'connect_timeout' => (int) env('AI_CONNECT_TIMEOUT', 10),

    'providers' => [
        'mock' => [
            'default_model' => 'mock-model',
            'base_url' => null,
        ],
        'openai' => [
            'default_model' => env('AI_OPENAI_MODEL', 'gpt-4o-mini'),
            'base_url' => env('AI_OPENAI_BASE_URL', 'https://api.openai.com/v1'),
        ],
        'openrouter' => [
            'default_model' => env('AI_OPENROUTER_MODEL', 'openai/gpt-4o-mini'),
            'base_url' => env('AI_OPENROUTER_BASE_URL', 'https://openrouter.ai/api/v1'),
        ],
        'ollama' => [
            'default_model' => env('AI_OLLAMA_MODEL', 'llama3'),
            'base_url' => env('AI_OLLAMA_BASE_URL', 'http://127.0.0.1:11434'),
        ],
    ],
];
