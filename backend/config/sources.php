<?php

return [
    'search_provider' => env('APPLYMATE_SOURCE_SEARCH_PROVIDER', 'local-fixture'),
    'search_url' => env('APPLYMATE_SOURCE_SEARCH_URL'),
    'require_https' => (bool) env('APPLYMATE_SOURCE_SEARCH_REQUIRE_HTTPS', true),
    'search_timeout' => (int) env('APPLYMATE_SOURCE_SEARCH_TIMEOUT', 20),
    'fixture_path' => env('APPLYMATE_SOURCE_SEARCH_FIXTURE'),
    'sync_min_interval_minutes' => (int) env('APPLYMATE_SOURCE_SYNC_MIN_INTERVAL', 360),
    'max_redirects' => (int) env('APPLYMATE_SOURCE_MAX_REDIRECTS', 3),
];
