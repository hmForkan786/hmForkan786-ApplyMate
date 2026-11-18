<?php

return [
    'default_provider' => env('AI_DEFAULT_PROVIDER', 'mock'),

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
