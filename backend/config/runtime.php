<?php

return [
    /*
     * Development-only escape hatch for running directly under XAMPP without
     * the packaged Runtime Manager. Keep disabled in deployed environments.
     */
    'local_fallback' => (bool) env('APPLYMATE_ALLOW_LOCAL_DATABASE_FALLBACK', false),

    /*
     * SHA-256 digest of the DPAPI-protected runtime control credential.
     * The plaintext credential is never stored here or passed to the browser.
     */
    'control_hash' => env('APPLYMATE_RUNTIME_CONTROL_HASH', ''),

    /*
     * Fresh identifier supplied by Runtime Manager for each Laravel launch.
     * It scopes admission to one runtime start so drain/exit state left by an
     * interrupted previous run cannot block the new runtime.
     */
    'start_generation' => env('APPLYMATE_RUNTIME_START_GENERATION', ''),

    /*
     * Typed Browser Dashboard lease lifetime. An expired lease is reported as
     * Unknown and blocks Stop; it is never silently removed or invalidated.
     */
    'lease_ttl_seconds' => (int) env('APPLYMATE_RUNTIME_LEASE_TTL_SECONDS', 60),

    /*
     * Enables the PHP self-exit shutdown function. Tests disable this so a
     * PHPUnit process is never signalled.
     */
    'self_exit_enabled' => (bool) env('APPLYMATE_RUNTIME_SELF_EXIT_ENABLED', true),

    /* Override used only by focused tests for unreadable-storage cases. */
    'activity_path' => env('APPLYMATE_RUNTIME_ACTIVITY_PATH', ''),
];
