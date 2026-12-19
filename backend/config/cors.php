<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Cross-Origin Resource Sharing (CORS) Configuration
    |--------------------------------------------------------------------------
    |
    | Here you may configure your settings for cross-origin resource sharing
    | or "CORS". This determines what cross-origin operations may execute
    | in web browsers. You are free to adjust these settings as needed.
    |
    | To learn more: https://developer.mozilla.org/en-US/docs/Web/HTTP/CORS
    |
    */

    'paths' => ['api/*', 'sanctum/csrf-cookie'],

    'allowed_methods' => ['*'],

    /*
    | First-party SPA origin. The packaged desktop app serves the built SPA
    | from the same origin as the API, so it needs no cross-origin entry and
    | the allowed list stays empty outside local development. Extra Vite/dev
    | server origins are only accepted in the local environment and never in a
    | packaged/testing/production deployment.
    */

    'allowed_origins' => env('APP_ENV', 'production') === 'local'
        ? array_values(array_unique(array_filter(array_merge(
            [env('APP_URL', 'http://127.0.0.1:8000')],
            [
                'http://localhost:8000',
                'http://127.0.0.1:8088',
                'http://localhost:8088',
                'http://localhost:5173',
                'http://127.0.0.1:5173',
            ],
        ))))
        : [],

    'allowed_origins_patterns' => [],

    'allowed_headers' => ['*'],

    'exposed_headers' => [],

    'max_age' => 0,

    'supports_credentials' => true,

];
