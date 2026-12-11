<?php

namespace Tests\Unit;

use App\Support\RuntimeDataPaths;
use Tests\TestCase;

final class RuntimeDataPathsTest extends TestCase
{
    /** @var array<string, string|false> */
    private array $saved = [];

    protected function tearDown(): void
    {
        foreach ($this->saved as $key => $value) {
            if ($value === false) {
                unset($_ENV[$key], $_SERVER[$key]);
                putenv($key);
            } else {
                $_ENV[$key] = $value;
                $_SERVER[$key] = $value;
                putenv($key.'='.$value);
            }
        }
        parent::tearDown();
    }

    private function saveEnvironment(): void
    {
        foreach ([
            'LARAVEL_STORAGE_PATH', 'VIEW_COMPILED_PATH', 'APP_CONFIG_CACHE',
            'APP_SERVICES_CACHE', 'APP_PACKAGES_CACHE', 'APP_ROUTES_CACHE', 'APP_EVENTS_CACHE',
        ] as $key) {
            if (! array_key_exists($key, $this->saved)) {
                $this->saved[$key] = $_ENV[$key] ?? false;
            }
        }
    }

    public function test_explicit_user_data_root_is_packaged(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => 'C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate']);
        $this->assertTrue($paths->isPackaged());
        $this->assertSame('C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate\\storage', $paths->storagePath());
        $this->assertSame('C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate\\storage\\framework\\views', $paths->storagePath('framework/views'));
    }

    public function test_state_dir_derives_user_data_root(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_STATE_DIR' => 'C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate\\runtime-state']);
        $this->assertTrue($paths->isPackaged());
        $this->assertSame('C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate', $paths->userDataRoot);
    }

    public function test_appdata_alone_is_not_packaged_mode(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPDATA' => 'C:\\Users\\Owner\\AppData\\Roaming']);
        $this->assertFalse($paths->isPackaged());
        $this->assertSame([], $paths->environmentOverrides());
    }

    public function test_environment_overrides_cover_storage_and_all_caches(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => 'C:\\Data\\ApplyMate']);
        $overrides = $paths->environmentOverrides();
        $this->assertSame('C:\\Data\\ApplyMate\\storage', $overrides['LARAVEL_STORAGE_PATH']);
        $this->assertSame('C:\\Data\\ApplyMate\\storage\\framework\\views', $overrides['VIEW_COMPILED_PATH']);
        foreach (['APP_CONFIG_CACHE', 'APP_SERVICES_CACHE', 'APP_PACKAGES_CACHE', 'APP_ROUTES_CACHE', 'APP_EVENTS_CACHE'] as $key) {
            $this->assertStringStartsWith('C:\\Data\\ApplyMate\\bootstrap\\cache\\', $overrides[$key], $key);
        }
    }

    public function test_apply_sets_framework_environment_and_storage_path_resolves_outside_install(): void
    {
        $this->saveEnvironment();
        $outside = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-data-path-test';
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => $outside]);
        $environment = [];
        $this->assertTrue($paths->apply($environment));
        $this->assertSame($outside.DIRECTORY_SEPARATOR.'storage', $_ENV['LARAVEL_STORAGE_PATH']);
        $resolved = str_replace('/', DIRECTORY_SEPARATOR, storage_path('framework/views'));
        $this->assertSame(
            $outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'views',
            $resolved
        );
        $this->assertSame($outside.DIRECTORY_SEPARATOR.'storage', $environment['LARAVEL_STORAGE_PATH']);
    }

    public function test_non_packaged_mode_does_not_change_environment(): void
    {
        $this->saveEnvironment();
        $before = $_ENV;
        $paths = RuntimeDataPaths::fromEnvironment([]);
        $this->assertFalse($paths->apply());
        $this->assertSame($before, $_ENV);
    }

    public function test_ensure_directories_stays_under_user_data_and_creates_cache(): void
    {
        $outside = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-data-dirs-test-'.bin2hex(random_bytes(6));
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => $outside]);
        $directories = $paths->ensureDirectories();
        $this->assertCount(7, $directories);
        foreach ($directories as $directory) {
            $this->assertStringStartsWith($outside.DIRECTORY_SEPARATOR, $directory);
            $this->assertDirectoryExists($directory);
        }
        foreach (['storage/framework/sessions', 'storage/framework/views', 'bootstrap/cache'] as $relative) {
            $this->assertDirectoryExists($outside.DIRECTORY_SEPARATOR.str_replace('/', DIRECTORY_SEPARATOR, $relative));
        }
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'data');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'sessions');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'views');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app'.DIRECTORY_SEPARATOR.'private');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app'.DIRECTORY_SEPARATOR.'public');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'logs');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage');
        @rmdir($outside.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache');
        @rmdir($outside.DIRECTORY_SEPARATOR.'bootstrap');
        @rmdir($outside);
    }

    public function test_package_cache_path_supports_write_and_atomic_rename(): void
    {
        $outside = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-data-cache-test-'.bin2hex(random_bytes(6));
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => $outside]);
        $paths->ensureDirectories();
        $cachePath = $paths->environmentOverrides()['APP_PACKAGES_CACHE'];
        $this->assertStringNotContainsString('\\\\?\\', $cachePath);
        $temporary = $cachePath.'.tmp';
        $this->assertNotFalse(file_put_contents($temporary, "<?php return [];\n"));
        $this->assertTrue(rename($temporary, $cachePath));
        $this->assertFileExists($cachePath);
        $this->assertSame("<?php return [];\n", file_get_contents($cachePath));

        @unlink($cachePath);
        @rmdir($outside.DIRECTORY_SEPARATOR.'bootstrap'.DIRECTORY_SEPARATOR.'cache');
        @rmdir($outside.DIRECTORY_SEPARATOR.'bootstrap');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'cache'.DIRECTORY_SEPARATOR.'data');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'sessions');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework'.DIRECTORY_SEPARATOR.'views');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'framework');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app'.DIRECTORY_SEPARATOR.'private');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app'.DIRECTORY_SEPARATOR.'public');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'app');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage'.DIRECTORY_SEPARATOR.'logs');
        @rmdir($outside.DIRECTORY_SEPARATOR.'storage');
        @rmdir($outside);
    }

    public function test_verbatim_user_data_root_is_normalized_to_drive_path(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => '\\\\?\\C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate']);
        $this->assertTrue($paths->isPackaged());
        $this->assertSame('C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate', $paths->userDataRoot);
        $overrides = $paths->environmentOverrides();
        foreach ($overrides as $key => $value) {
            $this->assertStringNotContainsString('\\\\?\\', $value, $key);
        }
        $this->assertSame(
            'C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate\\bootstrap\\cache\\packages.php',
            $overrides['APP_PACKAGES_CACHE'],
        );
    }

    public function test_verbatim_state_dir_derives_normalized_root(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_STATE_DIR' => '\\\\?\\C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate\\runtime-state']);
        $this->assertTrue($paths->isPackaged());
        $this->assertSame('C:\\Users\\Owner\\AppData\\Roaming\\ApplyMate', $paths->userDataRoot);
    }

    public function test_verbatim_unc_root_becomes_network_path(): void
    {
        $paths = RuntimeDataPaths::fromEnvironment(['APPLYMATE_USER_DATA_ROOT' => '\\\\?\\UNC\\server\\share\\ApplyMate']);
        $this->assertSame('\\\\server\\share\\ApplyMate', $paths->userDataRoot);
    }

    public function test_config_sources_use_storage_path_for_sessions_cache_views_and_logs(): void
    {
        $backend = dirname(__DIR__, 2);
        $session = file_get_contents($backend.'/config/session.php');
        $cache = file_get_contents($backend.'/config/cache.php');
        $logging = file_get_contents($backend.'/config/logging.php');
        $filesystems = file_get_contents($backend.'/config/filesystems.php');
        $view = file_get_contents($backend.'/config/view.php');
        $this->assertStringContainsString("storage_path('framework/sessions')", $session);
        $this->assertStringContainsString("storage_path('framework/cache/data')", $cache);
        $this->assertStringContainsString("storage_path('logs/laravel.log')", $logging);
        $this->assertStringContainsString("storage_path('app/private')", $filesystems);
        $this->assertStringContainsString("VIEW_COMPILED_PATH", $view);
    }
}
