<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Update Manifest
    |--------------------------------------------------------------------------
    |
    | Local manifest path used when no explicit manifest is supplied and no
    | release source is configured. Missing manifests must degrade to
    | "no update" without affecting the installed application.
    |
    */

    'manifest_path' => env(
        'APPLYMATE_UPDATE_MANIFEST_PATH',
        storage_path('app/updates/update-manifest.json')
    ),

    /*
    |--------------------------------------------------------------------------
    | Release Source
    |--------------------------------------------------------------------------
    |
    | Configurable trusted release source. HTTPS is required by default so a
    | local-first installation never depends on an insecure channel. The
    | application must continue working when this source is unreachable.
    |
    */

    'release_source_url' => env('APPLYMATE_UPDATE_SOURCE_URL'),

    // Update discovery provider. No production endpoint is invented.
    'provider' => env('APPLYMATE_UPDATE_PROVIDER', 'local-fixture'),

    'local_manifest_path' => env(
        'APPLYMATE_UPDATE_LOCAL_MANIFEST_PATH',
        storage_path('app/updates/update-manifest.json')
    ),

    'require_https' => (bool) env('APPLYMATE_UPDATE_REQUIRE_HTTPS', true),

    /*
     * Test-only escape hatch for disposable local acceptance. Never enable
     * in a production configuration.
     */
    'allow_local_package_source' => (bool) env('APPLYMATE_UPDATE_ALLOW_LOCAL_PACKAGE_SOURCE', false),

    'download_timeout_seconds' => (int) env('APPLYMATE_UPDATE_DOWNLOAD_TIMEOUT', 60),

    /*
     * Upper bound on the total uncompressed size an update package may expand
     * to during verification and extraction (decompression-bomb guard).
     */
    'max_uncompressed_bytes' => (int) env('APPLYMATE_UPDATE_MAX_UNCOMPRESSED_BYTES', 2147483648),

    /*
    |--------------------------------------------------------------------------
    | Managed Installation Layout
    |--------------------------------------------------------------------------
    |
    | The update engine activates versions through an explicit pointer file so
    | a half-written package can never become the active version. The default
    | root is inside storage; packaging may point APPLYMATE_UPDATE_INSTALL_ROOT
    | at the installed application directory.
    |
    */

    'install_root' => env(
        'APPLYMATE_UPDATE_INSTALL_ROOT',
        storage_path('app/updates/managed')
    ),

    'staging_root' => env(
        'APPLYMATE_UPDATE_STAGING_ROOT',
        storage_path('app/updates/staging')
    ),

    'recovery_root' => env(
        'APPLYMATE_UPDATE_RECOVERY_ROOT',
        storage_path('app/updates/recovery')
    ),

    /*
     * Optional source directory used to seed the currently installed version
     * into the version store the first time an update is applied.
     */
    'baseline_source' => env('APPLYMATE_UPDATE_BASELINE_SOURCE'),

    /*
    |--------------------------------------------------------------------------
    | Safety Gates
    |--------------------------------------------------------------------------
    */

    'minimum_free_bytes' => (int) env('APPLYMATE_UPDATE_MINIMUM_FREE_BYTES', 268435456),

    // Migrations are never run implicitly unless this is enabled AND the
    // verified manifest declares them.
    'allow_migrations' => (bool) env('APPLYMATE_UPDATE_ALLOW_MIGRATIONS', false),

    // When true, an update aborts if a recovery point cannot be created.
    'require_recovery_point' => (bool) env('APPLYMATE_UPDATE_REQUIRE_RECOVERY_POINT', true),

    /*
    |--------------------------------------------------------------------------
    | Publisher Authenticity
    |--------------------------------------------------------------------------
    |
    | Checksums prove integrity, not publisher identity. Signature verification
    | is disabled until a real public verification key is provisioned. Test
    | keys must only be used in disposable acceptance environments.
    |
    */

    // Release-pipeline inputs. Values are supplied by the owner at release
    // time; no production URL or key material is invented by the application.
    'manifest_url' => env('APPLYMATE_UPDATE_MANIFEST_URL'),
    'channel' => env('APPLYMATE_UPDATE_CHANNEL', 'stable'),
    'trusted_public_keys' => env('APPLYMATE_UPDATE_TRUSTED_PUBLIC_KEYS'),

    'signature' => [
        'required' => (bool) env('APPLYMATE_UPDATE_SIGNATURE_REQUIRED', false),
        'algorithm' => env('APPLYMATE_UPDATE_SIGNATURE_ALGORITHM', 'ed25519'),
        'public_key_path' => env('APPLYMATE_UPDATE_PUBLIC_KEY_PATH'),
        'key_id' => env('APPLYMATE_UPDATE_KEY_ID'),
    ],

];
