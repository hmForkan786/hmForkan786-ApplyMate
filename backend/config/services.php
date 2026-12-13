<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Third Party Services
    |--------------------------------------------------------------------------
    |
    | This file is for storing the credentials for third party services such
    | as Mailgun, Postmark, AWS and more. This file provides the de facto
    | location for this type of information, allowing packages to have
    | a conventional file to locate the various service credentials.
    |
    */

    'postmark' => [
        'token' => env('POSTMARK_TOKEN'),
    ],

    'ses' => [
        'key' => env('AWS_ACCESS_KEY_ID'),
        'secret' => env('AWS_SECRET_ACCESS_KEY'),
        'region' => env('AWS_DEFAULT_REGION', 'us-east-1'),
    ],

    'resend' => [
        'key' => env('RESEND_KEY'),
    ],

    'slack' => [
        'notifications' => [
            'bot_user_oauth_token' => env('SLACK_BOT_USER_OAUTH_TOKEN'),
            'channel' => env('SLACK_BOT_USER_DEFAULT_CHANNEL'),
        ],
    ],

    // Local Python browser worker (read-only extraction/form analysis). Token must match worker WORKER_TOKEN.
    'browser_worker' => [
        'url' => env('BROWSER_WORKER_URL', ''),
        'token' => env('BROWSER_WORKER_TOKEN', ''),
    ],


    // HMAC-signed Laravel → Python extraction bridge. Both values must be
    // owner-configured; an empty secret or URL keeps the bridge fail-closed.
    'source_worker' => [
        'url' => env('SOURCE_WORKER_URL', ''),
        'secret' => env('SOURCE_WORKER_SECRET', ''),
        'timeout' => (int) env('SOURCE_WORKER_TIMEOUT', 15),
    ],

    // Read-only Gmail integration. Credentials come from owner-provided env values.
    'gmail' => [
        'client_id' => env('GMAIL_CLIENT_ID'),
        'client_secret' => env('GMAIL_CLIENT_SECRET'),
        'redirect_uri' => env('GMAIL_REDIRECT_URI'),
    ],
];
