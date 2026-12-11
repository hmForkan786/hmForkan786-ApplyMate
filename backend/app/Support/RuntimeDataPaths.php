<?php

namespace App\Support;

/**
 * Single storage contract for packaged ApplyMate installations.
 *
 * Immutable program files live under %LOCALAPPDATA%\Programs\ApplyMate.
 * All runtime-generated Laravel data lives under %APPDATA%\ApplyMate.
 *
 * The class only computes non-secret paths and sets framework-supported
 * environment variables. It never creates, deletes or moves files, and never
 * handles credentials or secret material.
 */
final class RuntimeDataPaths
{
    private function __construct(
        public readonly string $userDataRoot,
    ) {
    }

    /** Build from an explicit environment map (defaults to the process environment). */
    public static function fromEnvironment(?array $environment = null): self
    {
        $environment ??= self::processEnvironment();

        $explicit = self::value($environment, 'APPLYMATE_USER_DATA_ROOT');
        if ($explicit !== '') {
            $normalized = self::stripVerbatimPrefix(str_replace('/', DIRECTORY_SEPARATOR, $explicit));

            return new self(rtrim($normalized, '\\/'));
        }

        $stateDir = self::value($environment, 'APPLYMATE_STATE_DIR');
        $stateDir = $stateDir !== '' ? self::stripVerbatimPrefix(str_replace('/', '\\', $stateDir)) : '';
        if ($stateDir !== '' && basename(rtrim($stateDir, '\\')) === 'runtime-state') {
            return new self(rtrim(dirname(rtrim(str_replace('/', DIRECTORY_SEPARATOR, $stateDir), '\\/')), '\\/'));
        }

        // APPDATA alone is not a packaged-mode signal: local XAMPP development
        // also has APPDATA. Only the explicit runtime variables opt in.
        return new self('');
    }

    public function isPackaged(): bool
    {
        return $this->userDataRoot !== '';
    }

    public function storagePath(string $suffix = ''): string
    {
        if (! $this->isPackaged()) {
            return '';
        }
        $root = $this->userDataRoot.DIRECTORY_SEPARATOR.'storage';
        if ($suffix === '') {
            return $root;
        }
        $normalized = str_replace(['/', '\\'], DIRECTORY_SEPARATOR, trim($suffix, '\\/'));
        return $root.DIRECTORY_SEPARATOR.$normalized;
    }

    public function bootstrapCachePath(string $name): string
    {
        if (! $this->isPackaged()) {
            return '';
        }
        return $this->userDataRoot.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.$name;
    }

    /**
     * Framework-supported environment overrides applied before the Laravel
     * application is created. LARAVEL_STORAGE_PATH is honoured by
     * Illuminate\Foundation\Application::storagePath(); APP_*_CACHE are
     * honoured by Application::normalizeCachePath().
     *
     * @return array<string, string>
     */
    public function environmentOverrides(): array
    {
        if (! $this->isPackaged()) {
            return [];
        }

        return [
            'LARAVEL_STORAGE_PATH' => $this->storagePath(),
            'VIEW_COMPILED_PATH' => $this->storagePath('framework/views'),
            'APP_CONFIG_CACHE' => $this->absoluteCachePath('config.php'),
            'APP_SERVICES_CACHE' => $this->absoluteCachePath('services.php'),
            'APP_PACKAGES_CACHE' => $this->absoluteCachePath('packages.php'),
            'APP_ROUTES_CACHE' => $this->absoluteCachePath('routes-v7.php'),
            'APP_EVENTS_CACHE' => $this->absoluteCachePath('events.php'),
        ];
    }

    /**
     * Create the required writable directories when in packaged mode.
     * Only paths under the application-data root are created; nothing is
     * deleted, moved or written inside the immutable install tree.
     *
     * @return list<string> created or already-present directories
     */
    public function ensureDirectories(): array
    {
        if (! $this->isPackaged()) {
            return [];
        }
        $directories = [
            $this->storagePath('app/private'),
            $this->storagePath('app/public'),
            $this->storagePath('framework/cache/data'),
            $this->storagePath('framework/sessions'),
            $this->storagePath('framework/views'),
            $this->storagePath('logs'),
            $this->bootstrapCachePath(''),
        ];
        $created = [];
        foreach ($directories as $directory) {
            $directory = rtrim($directory, '\\/');
            if (is_link($directory)) {
                throw new \RuntimeException('packaged_runtime_reparse_point_refused');
            }
            if (! is_dir($directory) && ! @mkdir($directory, 0775, true) && ! is_dir($directory)) {
                throw new \RuntimeException('packaged_runtime_directory_unavailable');
            }
            $created[] = $directory;
        }
        return $created;
    }

    /** Apply overrides to $_ENV, $_SERVER and putenv() when in packaged mode. */
    public function apply(?array &$environment = null): bool
    {
        $overrides = $this->environmentOverrides();
        if ($overrides === []) {
            return false;
        }
        foreach ($overrides as $key => $value) {
            $_ENV[$key] = $value;
            $_SERVER[$key] = $value;
            putenv($key.'='.$value);
            if ($environment !== null) {
                $environment[$key] = $value;
            }
        }
        return true;
    }

    /**
     * Return a normal Windows drive path. Laravel's normalizeCachePath()
     * accepts it as absolute once bootstrap registers the drive prefix via
     * Application::addAbsoluteCachePathPrefix(). Extended-length \\?\ paths
     * are intentionally avoided: PHP rename() rejects them (error 123).
     */
    private function absoluteCachePath(string $name): string
    {
        return $this->bootstrapCachePath($name);
    }

    /** @return array<string, string> */
    private static function processEnvironment(): array
    {
        $values = [];
        foreach (['APPLYMATE_USER_DATA_ROOT', 'APPLYMATE_STATE_DIR', 'APPDATA'] as $key) {
            $value = getenv($key);
            if ($value !== false) {
                $values[$key] = $value;
            }
        }
        return $values;
    }

    /**
     * Strip Win32 verbatim prefixes (\\?\, \\?\UNC\, \\.\) from a path.
     *
     * Launchers that canonicalize paths (Rust std::fs::canonicalize,
     * GetFinalPathNameByHandle) hand out verbatim paths. PHP stat calls
     * (is_dir/mkdir) and rename() mis-handle them — rename() to a
     * verbatim destination fails with Windows error 123 and orphans the
     * temp file (P16 startup failure: Filesystem::replace() writing
     * packages.php under %APPDATA%\ApplyMate\bootstrap\cache). Reducing
     * every launcher-supplied root to a normal drive path here keeps all
     * derived APP_*_CACHE / storage paths PHP-safe regardless of caller.
     */
    private static function stripVerbatimPrefix(string $path): string
    {
        if (str_starts_with($path, '\\\\?\\UNC\\')) {
            return '\\\\'.substr($path, 8);
        }
        if (str_starts_with($path, '\\\\?\\') || str_starts_with($path, '\\\\.\\')) {
            return substr($path, 4);
        }

        return $path;
    }

    private static function value(array $environment, string $key): string
    {
        $value = $environment[$key] ?? '';
        return is_scalar($value) ? trim((string) $value) : '';
    }
}
