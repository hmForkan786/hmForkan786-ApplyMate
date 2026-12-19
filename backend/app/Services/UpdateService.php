<?php

namespace App\Services;

use App\Models\UpdateState;
use App\Services\Update\UpdateProviderFactory;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Str;
use ZipArchive;

class UpdateService
{
    private const STATES = [
        'IDLE', 'CHECKING', 'UPDATE_AVAILABLE', 'DOWNLOADING', 'VERIFYING',
        'PREPARING', 'BACKING_UP', 'INSTALLING', 'MIGRATING',
        'VERIFYING_INSTALLATION', 'RESTART_REQUIRED', 'COMPLETED', 'FAILED',
        'RECOVERY_REQUIRED', 'ROLLING_BACK', 'ROLLED_BACK',
    ];

    private const TRANSIENT_STATES = [
        'CHECKING', 'DOWNLOADING', 'VERIFYING', 'PREPARING', 'BACKING_UP',
        'INSTALLING', 'MIGRATING', 'VERIFYING_INSTALLATION', 'ROLLING_BACK',
    ];

    private UpdateProviderFactory $providers;

    public function __construct(private UpdateTrustService $trust, ?UpdateProviderFactory $providers = null)
    {
        $this->providers = $providers ?? app(UpdateProviderFactory::class);
    }

    public function currentState(): UpdateState
    {
        return UpdateState::query()->orderByDesc('id')->first() ?? UpdateState::create(['state' => 'IDLE']);
    }

    public function transition(string $state, array $attributes = []): UpdateState
    {
        if (! in_array($state, self::STATES, true)) {
            throw new \InvalidArgumentException('Unknown update state: ' . $state);
        }

        $record = UpdateState::create(array_merge([
            'state' => $state,
            'started_at' => now(),
        ], $attributes));

        $this->journal(['state' => $state, 'attributes' => $attributes]);

        return $record;
    }

    public function currentVersion(): string
    {
        $current = $this->readPointer('current');

        return (string) ($current['version'] ?? config('app.version', '0.1.0'));
    }

    public function status(): array
    {
        $state = $this->currentState();
        $current = $this->readPointer('current');
        $previous = $this->readPointer('previous');
        $previousVersion = (string) ($previous['version'] ?? '');
        $metadata = is_array($state->metadata) ? $state->metadata : [];

        return [
            'state' => $state->state,
            'from_version' => $state->from_version,
            'to_version' => $state->to_version,
            'error' => $state->error_message,
            'current_version' => $current['version'] ?? config('app.version', '0.1.0'),
            'previous_version' => $previousVersion !== '' ? $previousVersion : null,
            'rollback_available' => $previousVersion !== ''
                && $this->safeVersion($previousVersion)
                && File::isDirectory($this->versionDir($previousVersion)),
            'recovery_required' => $state->state === 'RECOVERY_REQUIRED',
            'action_required' => $metadata['action_required'] ?? null,
            'metadata' => $metadata,
            'managed_root' => $this->managedRoot(),
        ];
    }

    public function checkForUpdates(?string $manifestPath = null, ?array $manifestContent = null): array
    {
        $this->transition('CHECKING');

        $manifest = null;

        if ($manifestContent !== null) {
            $manifest = $manifestContent;
        } elseif ($manifestPath !== null && $manifestPath !== '') {
            if (! File::exists($manifestPath)) {
                $this->transition('IDLE', ['error_message' => 'Update manifest not available.']);

                return ['status' => 'no_update', 'reason' => 'manifest_missing'];
            }
            $manifest = json_decode((string) File::get($manifestPath), true);
        } else {
            // Configurable provider first; the legacy fallback below preserves
            // the accepted Priority 4/5 update behavior.
            $provided = $this->providers->make()->fetchManifest();
            if (is_array($provided)) {
                $manifest = $provided;
            }
        }

        if ($manifest === null && $manifestPath === null && $manifestContent === null) {
            $source = (string) (config('updates.release_source_url') ?? '');
            if ($source !== '') {
                $fetched = $this->fetchRemoteManifest($source);
                if (! is_array($fetched)) {
                    $this->transition('IDLE', ['error_message' => 'Update source unavailable.']);

                    return ['status' => 'no_update', 'reason' => 'source_unavailable'];
                }
                $manifest = $fetched;
            } else {
                $path = (string) config('updates.manifest_path', storage_path('app/updates/update-manifest.json'));
                if (! File::exists($path)) {
                    $this->transition('IDLE', ['error_message' => 'Update manifest not available.']);

                    return ['status' => 'no_update', 'reason' => 'manifest_missing'];
                }
                $manifest = json_decode((string) File::get($path), true);
            }
        }

        $manifestError = $this->validateManifest(is_array($manifest) ? $manifest : []);
        if ($manifestError !== null) {
            $this->transition('FAILED', ['error_message' => 'Invalid update manifest: ' . $manifestError]);

            return ['status' => 'failed', 'reason' => 'invalid_manifest', 'detail' => $manifestError];
        }

        /** @var array $manifest */
        $trust = $this->trust->verify($manifest);
        if (! $trust['verified']) {
            $this->transition('FAILED', ['error_message' => 'Update signature rejected: ' . $trust['reason']]);

            return ['status' => 'failed', 'reason' => $trust['reason']];
        }

        $currentVersion = $this->currentVersion();
        if (version_compare($manifest['version'], $currentVersion, '<=')) {
            $this->transition('IDLE', ['error_message' => null]);

            return ['status' => 'up_to_date', 'current' => $currentVersion, 'available' => $manifest['version']];
        }

        $this->transition('UPDATE_AVAILABLE', [
            'from_version' => $currentVersion,
            'to_version' => $manifest['version'],
            'metadata' => $manifest,
        ]);

        return [
            'status' => 'update_available',
            'current' => $currentVersion,
            'available' => $manifest['version'],
            'manifest' => $manifest,
        ];
    }

    public function verifyPackage(string $packagePath, array $manifest, ?bool $signatureRequired = null): array
    {
        if (strtolower((string) ($manifest['platform'] ?? 'windows')) !== 'windows') {
            return ['verified' => false, 'reason' => 'unsupported_platform'];
        }

        $manifestError = $this->validateManifest($manifest);
        if ($manifestError !== null) {
            return ['verified' => false, 'reason' => 'invalid_manifest', 'detail' => $manifestError];
        }

        if (! File::exists($packagePath) || ! File::isFile($packagePath)) {
            return ['verified' => false, 'reason' => 'package_missing'];
        }

        if (isset($manifest['minimum_version']) && version_compare($this->currentVersion(), (string) $manifest['minimum_version'], '<')) {
            return ['verified' => false, 'reason' => 'incompatible_current_version'];
        }

        $hash = hash_file('sha256', $packagePath);
        if (! hash_equals(strtolower((string) $manifest['sha256']), strtolower((string) $hash))) {
            return ['verified' => false, 'reason' => 'checksum_mismatch'];
        }

        $actualSize = filesize($packagePath);
        if (isset($manifest['size_bytes']) && (int) $manifest['size_bytes'] !== (int) $actualSize) {
            return ['verified' => false, 'reason' => 'size_mismatch'];
        }

        if (strtolower(pathinfo($packagePath, PATHINFO_EXTENSION)) === 'zip') {
            $zip = new ZipArchive();
            if ($zip->open($packagePath) !== true) {
                return ['verified' => false, 'reason' => 'archive_unreadable'];
            }
            $backup = app(BackupService::class);
            $unsafe = $backup->assertSafeArchiveEntries($zip);
            if ($unsafe === null) {
                $unsafe = $backup->assertArchiveExpansionWithinLimit(
                    $zip,
                    max(1, (int) config('updates.max_uncompressed_bytes', 2147483648)),
                );
            }
            $zip->close();
            if ($unsafe !== null) {
                return ['verified' => false, 'reason' => 'unsafe_archive', 'detail' => $unsafe];
            }
        }

        $trust = $this->trust->verify($manifest, $signatureRequired);
        if (! $trust['verified']) {
            return ['verified' => false, 'reason' => $trust['reason']];
        }

        return [
            'verified' => true,
            'reason' => 'verified',
            'sha256' => $hash,
            'signature' => $trust['reason'],
        ];
    }

    public function downloadUpdate(array $manifest, ?string $targetDirectory = null): string
    {
        $manifestError = $this->validateManifest($manifest);
        if ($manifestError !== null) {
            throw new \RuntimeException('Invalid update manifest: ' . $manifestError);
        }

        $this->transition('DOWNLOADING', ['to_version' => $manifest['version'] ?? null]);

        $targetDirectory ??= storage_path('app/updates/downloads');
        File::ensureDirectoryExists($targetDirectory);

        $name = basename((string) ($manifest['package_url'] ?? $manifest['package_path'] ?? ''));
        $name = preg_replace('/[^A-Za-z0-9._-]/', '_', $name) ?? '';
        if ($name === '' || $name === '.' || $name === '..' || trim($name, '.') === '') {
            $name = 'applymate-' . (string) ($manifest['version'] ?? 'update') . '.zip';
        }
        $target = $targetDirectory . DIRECTORY_SEPARATOR . $name;

        try {
            $source = (string) ($manifest['package_url'] ?? '');
            if ($source !== '') {
                $this->downloadFromSource($source, $target);
            } else {
                $source = (string) ($manifest['package_path'] ?? '');
                if ($source === '' || ! File::exists($source)) {
                    throw new \RuntimeException('Update package source is unavailable.');
                }
                File::copy($source, $target);
            }

            $verification = $this->verifyPackage($target, $manifest);
            if (! $verification['verified']) {
                throw new \RuntimeException('Update package verification failed: ' . $verification['reason']);
            }
        } catch (\Throwable $exception) {
            File::delete($target);
            File::delete($target . '.part');
            $this->transition('FAILED', ['error_message' => $exception->getMessage()]);

            throw $exception;
        }

        $this->transition('VERIFYING', [
            'package_path' => $target,
            'package_sha256' => $verification['sha256'] ?? null,
        ]);

        return $target;
    }

    public function preflight(array $manifest, ?string $packagePath = null): array
    {
        $checks = [];

        $checks['manifest'] = $this->validateManifest($manifest) === null
            ? ['ok' => true, 'detail' => 'manifest valid']
            : ['ok' => false, 'detail' => (string) $this->validateManifest($manifest)];

        if ($packagePath !== null && $packagePath !== '') {
            $verification = $this->verifyPackage($packagePath, $manifest);
            $checks['package'] = [
                'ok' => $verification['verified'],
                'detail' => (string) ($verification['reason'] ?? 'unknown'),
            ];
        } else {
            $checks['package'] = ['ok' => true, 'detail' => 'deferred to download stage'];
        }

        $installRoot = $this->managedRoot();
        try {
            File::ensureDirectoryExists($installRoot);
            $probe = $installRoot . DIRECTORY_SEPARATOR . '.write-probe-' . Str::random(8);
            File::put($probe, 'probe');
            File::delete($probe);
            $writable = true;
        } catch (\Throwable) {
            $writable = false;
        }
        $checks['install_root_writable'] = ['ok' => $writable, 'detail' => $installRoot];

        $free = @disk_free_space($installRoot);
        $required = (int) ($manifest['size_bytes'] ?? 0) + (int) config('updates.minimum_free_bytes', 268435456);
        $checks['disk_space'] = [
            'ok' => $free !== false && $free >= $required,
            'detail' => $free === false ? 'unavailable' : ('free=' . $free . ' required=' . $required),
        ];

        $schema = $this->schemaVersion();
        $checks['database'] = [
            'ok' => ($schema['readable'] ?? false) === true,
            'detail' => (string) ($schema['signature'] ?? 'unavailable'),
        ];

        $previous = $this->readPointer('previous');
        $baselineAvailable = $this->readPointer('current') !== null
            || File::isDirectory($this->versionDir((string) config('app.version', '0.1.0')))
            || (is_string(config('updates.baseline_source')) && File::isDirectory((string) config('updates.baseline_source')));
        $checks['rollback_baseline'] = [
            'ok' => $previous !== null || $baselineAvailable,
            'detail' => $previous['version'] ?? ($baselineAvailable ? 'seedable' : 'unavailable'),
        ];

        $checks['migration_policy'] = [
            'ok' => ! ($manifest['requires_migration'] ?? false) || (bool) config('updates.allow_migrations', false),
            'detail' => ($manifest['requires_migration'] ?? false)
                ? ((bool) config('updates.allow_migrations', false) ? 'migrations enabled' : 'migrations disabled by policy')
                : 'no migration declared',
        ];

        $ok = true;
        foreach ($checks as $check) {
            $ok = $ok && (bool) $check['ok'];
        }

        return ['ok' => $ok, 'checks' => $checks];
    }

    public function installUpdate(string $packagePath, array $manifest): array
    {
        $verification = $this->verifyPackage($packagePath, $manifest);
        if (! $verification['verified']) {
            $this->transition('FAILED', ['error_message' => $verification['reason']]);

            return ['status' => 'failed', 'reason' => $verification['reason']];
        }

        $preflight = $this->preflight($manifest, $packagePath);
        if (! $preflight['ok']) {
            $failed = array_keys(array_filter($preflight['checks'], static fn ($check) => ! $check['ok']));
            $this->transition('FAILED', ['error_message' => 'preflight_failed: ' . implode(',', $failed)]);

            return ['status' => 'failed', 'reason' => 'preflight_failed', 'checks' => $preflight['checks']];
        }

        $currentVersion = $this->currentVersion();
        $baseline = $this->ensureBaseline($currentVersion);
        if ($baseline === null) {
            $this->transition('FAILED', ['error_message' => 'rollback_baseline_unavailable']);

            return ['status' => 'failed', 'reason' => 'rollback_baseline_unavailable'];
        }

        $recoveryPath = null;
        $this->transition('BACKING_UP', ['from_version' => $currentVersion, 'to_version' => $manifest['version']]);
        try {
            $recovery = app(BackupService::class)->createBackup(
                (string) config('updates.recovery_root', storage_path('app/updates/recovery'))
            );
            $recoveryPath = (string) $recovery['archive_path'];
        } catch (\Throwable $exception) {
            if ((bool) config('updates.require_recovery_point', true)) {
                $this->transition('FAILED', ['error_message' => 'recovery_point_unavailable: ' . $exception->getMessage()]);

                return ['status' => 'failed', 'reason' => 'recovery_point_unavailable'];
            }
        }

        $schemaBefore = $this->schemaVersion();

        $staged = null;
        try {
            $this->transition('PREPARING', ['to_version' => $manifest['version']]);
            $staged = $this->extractPackage($packagePath, (string) $manifest['version'], $manifest);
        } catch (\Throwable $exception) {
            if ($staged !== null) {
                File::deleteDirectory($staged);
            }
            $this->transition('FAILED', ['error_message' => 'preparation_failed: ' . $exception->getMessage()]);

            return ['status' => 'failed', 'reason' => 'preparation_failed', 'detail' => $exception->getMessage()];
        }

        try {
            if (($manifest['requires_migration'] ?? false) === true) {
                $this->transition('MIGRATING', ['to_version' => $manifest['version']]);
                if (! (bool) config('updates.allow_migrations', false)) {
                    throw new \RuntimeException('migration_not_allowed');
                }
                Artisan::call('migrate', ['--force' => true]);
            }

            $schemaAfter = $this->schemaVersion();

            $this->transition('INSTALLING', ['to_version' => $manifest['version']]);
            $this->activateVersion((string) $manifest['version'], $staged, $manifest, $baseline);

            $this->transition('VERIFYING_INSTALLATION', ['to_version' => $manifest['version']]);
            $active = $this->verifyActive((string) $manifest['version'], $manifest);
            if (! $active['ok']) {
                $this->transition('RECOVERY_REQUIRED', [
                    'error_message' => 'activation_verification_failed',
                    'metadata' => [
                        'previous_version' => $baseline['version'] ?? null,
                        'schema_before' => $schemaBefore['signature'] ?? null,
                        'schema_after' => $schemaAfter['signature'] ?? null,
                        'recovery_path' => $recoveryPath,
                        'action_required' => 'Run rollback to restore the previous version.',
                    ],
                ]);

                return ['status' => 'recovery_required', 'reason' => 'activation_verification_failed', 'checks' => $active['checks']];
            }

            $metadata = [
                'previous_version' => $baseline['version'] ?? null,
                'schema_before' => $schemaBefore['signature'] ?? null,
                'schema_after' => $schemaAfter['signature'] ?? null,
                'recovery_path' => $recoveryPath,
                'installed_to' => $this->versionDir((string) $manifest['version']),
                'signature' => $verification['signature'] ?? null,
            ];

            $this->transition('COMPLETED', [
                'from_version' => $currentVersion,
                'to_version' => $manifest['version'],
                'completed_at' => now(),
                'metadata' => $metadata,
            ]);

            return [
                'status' => 'completed',
                'version' => $manifest['version'],
                'previous_version' => $baseline['version'] ?? null,
                'installed_to' => $metadata['installed_to'],
                'recovery_path' => $recoveryPath,
                'schema_changed' => ($schemaBefore['signature'] ?? null) !== ($schemaAfter['signature'] ?? null),
                'verification' => $active['checks'],
            ];
        } catch (\Throwable $exception) {
            File::deleteDirectory($staged);
            $this->transition('FAILED', [
                'error_message' => 'installation_failed: ' . $exception->getMessage(),
                'metadata' => [
                    'previous_version' => $baseline['version'] ?? null,
                    'schema_before' => $schemaBefore['signature'] ?? null,
                    'schema_after' => $this->schemaVersion()['signature'] ?? null,
                    'recovery_path' => $recoveryPath,
                ],
            ]);

            return ['status' => 'failed', 'reason' => 'installation_failed', 'detail' => $exception->getMessage()];
        }
    }

    public function rollback(?string $reason = null): array
    {
        $state = $this->currentState();
        $metadata = is_array($state->metadata) ? $state->metadata : [];

        $previous = $this->readPointer('previous');
        $targetVersion = (string) ($previous['version'] ?? $metadata['previous_version'] ?? '');

        if ($targetVersion === '') {
            $this->transition('FAILED', ['error_message' => 'no_previous_version']);

            return ['status' => 'failed', 'reason' => 'no_previous_version'];
        }

        if (! $this->safeVersion($targetVersion) || ! File::isDirectory($this->versionDir($targetVersion))) {
            $this->transition('FAILED', ['error_message' => 'previous_version_missing']);

            return ['status' => 'failed', 'reason' => 'previous_version_missing', 'version' => $targetVersion];
        }

        $failedVersion = $this->currentVersion();
        $this->transition('ROLLING_BACK', [
            'from_version' => $failedVersion,
            'to_version' => $targetVersion,
            'metadata' => ['reason' => $reason],
        ]);

        $schemaBefore = $metadata['schema_before'] ?? null;
        $schemaAfter = $metadata['schema_after'] ?? ($this->schemaVersion()['signature'] ?? null);
        $databaseRestored = false;
        $recoveryPath = (string) ($metadata['recovery_path'] ?? '');

        if ($schemaBefore !== null && $schemaAfter !== null && $schemaBefore !== $schemaAfter) {
            if ($recoveryPath === '' || ! File::exists($recoveryPath)) {
                $this->transition('RECOVERY_REQUIRED', [
                    'error_message' => 'database_downgrade_requires_recovery_point',
                    'metadata' => [
                        'previous_version' => $targetVersion,
                        'failed_version' => $failedVersion,
                        'schema_before' => $schemaBefore,
                        'schema_after' => $schemaAfter,
                        'action_required' => 'A verified pre-update database recovery point is required before the schema can be downgraded.',
                    ],
                ]);

                return [
                    'status' => 'recovery_required',
                    'reason' => 'database_downgrade_requires_recovery_point',
                    'previous_version' => $targetVersion,
                ];
            }

            $verification = app(BackupService::class)->verifyBackup($recoveryPath);
            if (! ($verification['verified'] ?? false)) {
                $this->transition('RECOVERY_REQUIRED', [
                    'error_message' => 'recovery_point_invalid',
                    'metadata' => ['recovery_path' => $recoveryPath],
                ]);

                return ['status' => 'recovery_required', 'reason' => 'recovery_point_invalid'];
            }

            try {
                app(RestoreService::class)->restore($recoveryPath, 'database', true);
                $databaseRestored = true;
            } catch (\Throwable $exception) {
                $this->transition('RECOVERY_REQUIRED', [
                    'error_message' => 'database_recovery_failed: ' . $exception->getMessage(),
                    'metadata' => ['recovery_path' => $recoveryPath],
                ]);

                return ['status' => 'recovery_required', 'reason' => 'database_recovery_failed', 'detail' => $exception->getMessage()];
            }
        }

        try {
            $this->activateVersion($targetVersion, null, [], $previous, true);
            $active = $this->verifyActive($targetVersion, []);
            if (! $active['ok']) {
                throw new \RuntimeException('rollback_verification_failed');
            }
        } catch (\Throwable $exception) {
            $this->transition('RECOVERY_REQUIRED', [
                'error_message' => $exception->getMessage(),
                'metadata' => [
                    'previous_version' => $targetVersion,
                    'database_restored' => $databaseRestored,
                    'action_required' => 'Manual recovery is required; artifacts were preserved.',
                ],
            ]);

            return ['status' => 'recovery_required', 'reason' => $exception->getMessage()];
        }

        $this->transition('ROLLED_BACK', [
            'from_version' => $failedVersion,
            'to_version' => $targetVersion,
            'completed_at' => now(),
            'metadata' => [
                'reason' => $reason,
                'database_restored' => $databaseRestored,
                'recovery_path' => $recoveryPath !== '' ? $recoveryPath : null,
                'verification' => $active['checks'],
            ],
        ]);

        return [
            'status' => 'rolled_back',
            'version' => $targetVersion,
            'from_version' => $failedVersion,
            'database_restored' => $databaseRestored,
            'verification' => $active['checks'],
        ];
    }

    public function recoverInterrupted(): array
    {
        $state = $this->currentState();

        if (! in_array($state->state, self::TRANSIENT_STATES, true)) {
            return ['status' => 'no_recovery_required', 'state' => $state->state];
        }

        $this->transition('RECOVERY_REQUIRED', [
            'error_message' => 'interrupted_update_detected',
            'metadata' => array_merge(is_array($state->metadata) ? $state->metadata : [], [
                'interrupted_state' => $state->state,
                'action_required' => 'Review update status and run rollback if a previous version is available.',
            ]),
        ]);

        return ['status' => 'recovery_required', 'reason' => 'interrupted_update_detected', 'previous_state' => $state->state];
    }

    private function validateManifest(array $manifest): ?string
    {
        if (empty($manifest['version']) || ! is_string($manifest['version']) || ! $this->safeVersion($manifest['version'])) {
            return 'version_invalid';
        }

        if (empty($manifest['sha256']) || ! is_string($manifest['sha256']) || preg_match('/^[a-f0-9]{64}$/i', $manifest['sha256']) !== 1) {
            return 'sha256_invalid';
        }

        if (isset($manifest['platform']) && strtolower((string) $manifest['platform']) !== 'windows') {
            return 'platform_unsupported';
        }

        if (isset($manifest['size_bytes']) && (! is_numeric($manifest['size_bytes']) || (int) $manifest['size_bytes'] < 0)) {
            return 'size_invalid';
        }

        if (isset($manifest['minimum_version']) && ! is_string($manifest['minimum_version'])) {
            return 'minimum_version_invalid';
        }

        if (isset($manifest['files'])) {
            if (! is_array($manifest['files'])) {
                return 'files_invalid';
            }
            $backup = app(BackupService::class);
            foreach ($manifest['files'] as $file) {
                if (! is_array($file) || empty($file['path']) || empty($file['sha256'])) {
                    return 'files_invalid';
                }
                if (! $backup->entryNameIsSafe((string) $file['path'])) {
                    return 'files_unsafe_path';
                }
                if (preg_match('/^[a-f0-9]{64}$/i', (string) $file['sha256']) !== 1) {
                    return 'files_hash_invalid';
                }
            }
        }

        return null;
    }

    private function downloadFromSource(string $source, string $target): void
    {
        $scheme = strtolower((string) parse_url($source, PHP_URL_SCHEME));
        $allowLocal = (bool) config('updates.allow_local_package_source', false);

        if ($scheme === 'file') {
            if (! $allowLocal) {
                throw new \RuntimeException('Untrusted update source: local file sources are disabled.');
            }
            $path = $this->localFilePath($source);
            if ($path === '' || ! File::exists($path)) {
                throw new \RuntimeException('Update source file is unavailable.');
            }
            File::copy($path, $target);

            return;
        }

        if ($scheme !== 'https') {
            $host = (string) parse_url($source, PHP_URL_HOST);
            $isLoopback = in_array($host, ['127.0.0.1', 'localhost', '::1'], true);
            if (! ($allowLocal && $scheme === 'http' && $isLoopback)) {
                throw new \RuntimeException('Untrusted update source: HTTPS is required.');
            }
        }

        $response = Http::withOptions(['verify' => true])
            ->withoutRedirecting()
            ->timeout((int) config('updates.download_timeout_seconds', 60))
            ->get($source);

        if (! $response->successful()) {
            throw new \RuntimeException('Update download failed with status ' . $response->status());
        }

        File::put($target . '.part', $response->body());
        if (! File::move($target . '.part', $target)) {
            throw new \RuntimeException('Unable to persist downloaded update.');
        }
    }

    private function localFilePath(string $source): string
    {
        $path = rawurldecode((string) parse_url($source, PHP_URL_PATH));
        if (preg_match('/^\/[A-Za-z]:/', $path) === 1) {
            $path = substr($path, 1);
        }

        return $path;
    }

    private function fetchRemoteManifest(string $source): ?array
    {
        $scheme = strtolower((string) parse_url($source, PHP_URL_SCHEME));
        $allowLocal = (bool) config('updates.allow_local_package_source', false);

        if ($scheme === 'file') {
            if (! $allowLocal) {
                return null;
            }
            $path = $this->localFilePath($source);

            return $path !== '' && File::exists($path)
                ? json_decode((string) File::get($path), true)
                : null;
        }

        if ($scheme !== 'https' && ! $allowLocal) {
            return null;
        }

        try {
            $response = Http::withOptions(['verify' => true])
                ->withoutRedirecting()
                ->timeout((int) config('updates.download_timeout_seconds', 60))
                ->get($source);
        } catch (\Throwable) {
            return null;
        }

        return $response->successful() ? json_decode($response->body(), true) : null;
    }

    private function ensureBaseline(string $currentVersion): ?array
    {
        $existing = $this->readPointer('current');
        if ($existing !== null && File::isDirectory($this->versionDir((string) $existing['version']))) {
            return $existing;
        }

        if (! $this->safeVersion($currentVersion)) {
            return null;
        }

        $target = $this->versionDir($currentVersion);
        if (! File::isDirectory($target)) {
            $source = (string) (config('updates.baseline_source') ?? '');
            if ($source === '' || ! File::isDirectory($source)) {
                return null;
            }
            File::ensureDirectoryExists($target);
            $this->copyTree($source, $target);
        }

        $pointer = [
            'version' => $currentVersion,
            'activated_at' => now()->toIso8601String(),
            'source' => 'baseline',
            'entrypoint' => null,
        ];
        $this->writePointer('current', $pointer);

        return $pointer;
    }

    private function extractPackage(string $packagePath, string $version, array $manifest): string
    {
        if (! $this->safeVersion($version)) {
            throw new \RuntimeException('Invalid target version.');
        }

        $stagingRoot = (string) config('updates.staging_root', storage_path('app/updates/staging'));
        File::ensureDirectoryExists($stagingRoot);
        $staged = $stagingRoot . DIRECTORY_SEPARATOR . $version . '-' . Str::random(10);
        File::ensureDirectoryExists($staged);

        if (strtolower(pathinfo($packagePath, PATHINFO_EXTENSION)) !== 'zip') {
            File::copy($packagePath, $staged . DIRECTORY_SEPARATOR . basename($packagePath));

            return $staged;
        }

        $zip = new ZipArchive();
        if ($zip->open($packagePath) !== true) {
            throw new \RuntimeException('Update package is unreadable.');
        }

        try {
            $backup = app(BackupService::class);
            $unsafe = $backup->assertSafeArchiveEntries($zip);
            if ($unsafe !== null) {
                throw new \RuntimeException('Unsafe update package: ' . $unsafe);
            }

            $maxBytes = max(1, (int) config('updates.max_uncompressed_bytes', 2147483648));
            $oversized = $backup->assertArchiveExpansionWithinLimit($zip, $maxBytes);
            if ($oversized !== null) {
                throw new \RuntimeException('Unsafe update package: ' . $oversized);
            }

            $budget = $maxBytes;
            for ($index = 0; $index < $zip->numFiles; $index++) {
                $name = $zip->getNameIndex($index);
                if ($name === false || str_ends_with($name, '/')) {
                    continue;
                }
                $destination = $staged . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $name);
                File::ensureDirectoryExists(dirname($destination));
                $input = $zip->getStream($name);
                if ($input === false) {
                    throw new \RuntimeException('Unable to read update entry: ' . $name);
                }
                $output = fopen($destination, 'wb');
                if ($output === false) {
                    fclose($input);
                    throw new \RuntimeException('Unable to stage update entry: ' . $name);
                }
                $budget -= $backup->copyStreamWithLimit($input, $output, $budget);
                fclose($input);
                fclose($output);
            }
        } finally {
            $zip->close();
        }

        foreach ((array) ($manifest['files'] ?? []) as $file) {
            $path = $staged . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, (string) $file['path']);
            if (! File::exists($path) || ! hash_equals(strtolower((string) $file['sha256']), hash_file('sha256', $path))) {
                throw new \RuntimeException('Staged file verification failed: ' . $file['path']);
            }
        }

        return $staged;
    }

    private function activateVersion(string $version, ?string $stagedDir, array $manifest, ?array $previous, bool $rollback = false): void
    {
        if (! $this->safeVersion($version)) {
            throw new \RuntimeException('Invalid version.');
        }

        $versionDirectory = $this->versionDir($version);

        if ($stagedDir !== null) {
            File::ensureDirectoryExists(dirname($versionDirectory));
            if (File::isDirectory($versionDirectory)) {
                $replaced = $versionDirectory . '.replaced-' . date('YmdHis');
                File::move($versionDirectory, $replaced);
            }
            File::move($stagedDir, $versionDirectory);
        }

        if (! File::isDirectory($versionDirectory)) {
            throw new \RuntimeException('Version directory is missing: ' . $version);
        }

        if ($previous !== null) {
            $this->writePointer('previous', $previous);
        }

        $this->writePointer('current', [
            'version' => $version,
            'activated_at' => now()->toIso8601String(),
            'source' => $rollback ? 'rollback' : 'update',
            'entrypoint' => $manifest['entrypoint'] ?? null,
        ]);
    }

    private function verifyActive(string $expectedVersion, array $manifest): array
    {
        $checks = [];
        $current = $this->readPointer('current');

        $checks['pointer'] = [
            'ok' => ($current['version'] ?? null) === $expectedVersion,
            'detail' => (string) ($current['version'] ?? 'missing'),
        ];

        $checks['version_directory'] = [
            'ok' => File::isDirectory($this->versionDir($expectedVersion)),
            'detail' => $this->versionDir($expectedVersion),
        ];

        $entrypoint = $manifest['entrypoint'] ?? ($current['entrypoint'] ?? null);
        if (is_string($entrypoint) && $entrypoint !== '') {
            $checks['entrypoint'] = [
                'ok' => File::exists($this->versionDir($expectedVersion) . DIRECTORY_SEPARATOR . str_replace('/', DIRECTORY_SEPARATOR, $entrypoint)),
                'detail' => $entrypoint,
            ];
        }

        try {
            DB::select('select 1');
            $databaseOk = true;
        } catch (\Throwable) {
            $databaseOk = false;
        }

        $checks['database'] = ['ok' => $databaseOk, 'detail' => $databaseOk ? 'reachable' : 'unreachable'];

        $ok = true;
        foreach ($checks as $check) {
            $ok = $ok && (bool) $check['ok'];
        }

        return ['ok' => $ok, 'checks' => $checks];
    }

    private function schemaVersion(): array
    {
        try {
            $count = (int) DB::table('migrations')->count();
            $batch = (int) (DB::table('migrations')->max('batch') ?? 0);
            $latest = (string) (DB::table('migrations')->orderByDesc('id')->value('migration') ?? '');

            return [
                'readable' => true,
                'count' => $count,
                'batch' => $batch,
                'latest' => $latest,
                'signature' => $count . ':' . $batch . ':' . $latest,
            ];
        } catch (\Throwable) {
            return ['readable' => false, 'signature' => null];
        }
    }

    private function managedRoot(): string
    {
        return (string) config('updates.install_root', storage_path('app/updates/managed'));
    }

    private function versionDir(string $version): string
    {
        return $this->managedRoot() . DIRECTORY_SEPARATOR . 'versions' . DIRECTORY_SEPARATOR . $version;
    }

    private function pointerPath(string $name): string
    {
        return $this->managedRoot() . DIRECTORY_SEPARATOR . 'state' . DIRECTORY_SEPARATOR . $name . '.json';
    }

    private function readPointer(string $name): ?array
    {
        $path = $this->pointerPath($name);
        if (! File::exists($path)) {
            return null;
        }

        $decoded = json_decode((string) File::get($path), true);

        return is_array($decoded) && ! empty($decoded['version']) ? $decoded : null;
    }

    private function writePointer(string $name, array $payload): void
    {
        $path = $this->pointerPath($name);
        File::ensureDirectoryExists(dirname($path));
        $temporary = $path . '.tmp-' . Str::random(6);
        File::put($temporary, json_encode($payload, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));
        if (! File::move($temporary, $path)) {
            throw new \RuntimeException('Unable to persist update pointer: ' . $name);
        }
    }

    private function safeVersion(string $version): bool
    {
        return $version !== ''
            && strlen($version) <= 64
            && preg_match('/^[0-9A-Za-z][0-9A-Za-z._-]*$/', $version) === 1
            && ! str_contains($version, '..');
    }

    private function copyTree(string $source, string $target): void
    {
        File::ensureDirectoryExists($target);
        foreach (File::allFiles($source) as $file) {
            $relative = substr($file->getPathname(), strlen(rtrim($source, DIRECTORY_SEPARATOR)) + 1);
            $destination = $target . DIRECTORY_SEPARATOR . $relative;
            File::ensureDirectoryExists(dirname($destination));
            File::copy($file->getPathname(), $destination);
        }
    }

    private function journal(array $event): void
    {
        try {
            $path = $this->managedRoot() . DIRECTORY_SEPARATOR . 'state' . DIRECTORY_SEPARATOR . 'journal.jsonl';
            File::ensureDirectoryExists(dirname($path));
            File::append($path, json_encode(array_merge(['at' => now()->toIso8601String()], $event), JSON_UNESCAPED_SLASHES) . "\n");
        } catch (\Throwable) {
            // Journaling is diagnostic; it must never break an update.
        }
    }
}
