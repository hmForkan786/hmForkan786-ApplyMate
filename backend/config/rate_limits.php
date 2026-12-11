<?php

/*
|--------------------------------------------------------------------------
| API Rate Limits
|--------------------------------------------------------------------------
|
| Named throttle limiters are registered in AppServiceProvider and applied
| in routes/api.php / bootstrap/app.php. All values are env-configurable;
| the defaults below are production-safe starting points for a local,
| single-user desktop deployment and must never be hardcoded elsewhere.
|
| - `api`           Global authenticated API limiter (per user, else per IP).
| - `api-import`    Stricter quota for import/discovery/sync endpoints.
| - `api-ai`        Stricter quota for AI analyze/generation endpoints.
|
*/

return [
    'api_per_minute' => (int) env('API_RATE_LIMIT_PER_MINUTE', 120),
    'import_per_minute' => (int) env('API_IMPORT_RATE_LIMIT_PER_MINUTE', 10),
    'ai_per_minute' => (int) env('API_AI_RATE_LIMIT_PER_MINUTE', 30),
];
