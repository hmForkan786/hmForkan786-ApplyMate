<?php

return [
    /*
     * Live catalog access requires separate owner approval. When disabled,
     * no OpenRouter catalog request is made and cached metadata only is used.
     */
    'catalog' => [
        'live_enabled' => (bool) env('AI_CATALOG_LIVE_ENABLED', false),
        'cache_ttl_seconds' => (int) env('AI_CATALOG_CACHE_TTL', 21600),
        'timeout' => (int) env('AI_CATALOG_TIMEOUT', 20),
        'connect_timeout' => (int) env('AI_CATALOG_CONNECT_TIMEOUT', 10),
    ],

    /*
     * Policy enforcement is implemented but activated only after live catalog
     * verification has been approved and completed.
     */
    'policy' => [
        'enforce' => (bool) env('AI_SAFETY_ENFORCE', false),
        'allow_paid_models' => false,
        'allow_unknown_pricing' => false,
        'allow_deprecated_models' => false,
        'enabled_providers' => ['openrouter', 'ollama', 'mock'],
        'openai_enabled' => false,
    ],

    'limits' => [
        'per_request_input_tokens' => 12000,
        'per_request_output_tokens' => 4096,
        'global_daily_requests' => 200,
        'global_monthly_requests' => 4000,
        'user_daily_requests' => 50,
        'user_monthly_requests' => 1000,
    ],
];
