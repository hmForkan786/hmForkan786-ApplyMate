<?php

namespace Tests\Feature;

use App\Models\Permission;
use App\Models\Role;
use App\Models\User;
use Database\Seeders\DatabaseSeeder;
use Database\Seeders\RolesAndPermissionsSeeder;
use Illuminate\Console\Command;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Hash;
use Tests\TestCase;

/**
 * Step 2: idempotent RBAC seeding, environment-gated test user, and the
 * applymate:create-admin provisioning command (options/env, no hardcoded
 * credentials, existing users never modified).
 */
class SeedAndAdminTest extends TestCase
{
    use RefreshDatabase;

    public function test_roles_and_permissions_seeder_is_idempotent(): void
    {
        $seeder = new RolesAndPermissionsSeeder;
        $seeder->run();
        $seeder->run();

        $this->assertSame(
            count(config('rbac.permissions')),
            Permission::count(),
        );
        $this->assertSame(4, Role::count());

        $superAdmin = Role::where('name', 'super-admin')->firstOrFail();
        $this->assertTrue($superAdmin->is_super_admin);
        $this->assertSame(
            count(config('rbac.permissions')),
            $superAdmin->permissions()->count(),
        );

        $adminPerms = Role::where('name', 'admin')->firstOrFail()
            ->permissions()->pluck('name')->sort()->values()->all();
        $this->assertSame(
            collect(config('rbac.role_permissions.admin'))->sort()->values()->all(),
            $adminPerms,
        );

        $userPerms = Role::where('name', 'user')->firstOrFail()
            ->permissions()->pluck('name')->all();
        $this->assertNotContains('roles.view', $userPerms);
        $this->assertContains('jobs.view', $userPerms);
    }

    public function test_database_seeder_gates_test_user_by_environment(): void
    {
        config(['app.env' => 'production']);
        (new DatabaseSeeder)->run();
        $this->assertDatabaseMissing('users', ['email' => 'test@example.com']);
        $this->assertDatabaseHas('roles', ['name' => 'super-admin']);

        config(['app.env' => 'testing']);
        (new DatabaseSeeder)->run();
        $this->assertDatabaseHas('users', ['email' => 'test@example.com']);

        // Re-running stays safe (no unique-email failure, no duplicate).
        (new DatabaseSeeder)->run();
        $this->assertSame(1, User::where('email', 'test@example.com')->count());
    }

    public function test_create_admin_command_with_options(): void
    {
        $exit = Artisan::call('applymate:create-admin', [
            '--name' => 'First Admin',
            '--email' => 'admin@example.com',
            '--password' => 'Correct-Horse-Battery-1!',
        ]);

        $this->assertSame(Command::SUCCESS, $exit);

        $user = User::where('email', 'admin@example.com')->firstOrFail();
        $this->assertTrue($user->is_admin);
        $this->assertTrue($user->hasRole('admin'));
        $this->assertTrue(Hash::check('Correct-Horse-Battery-1!', $user->password));
    }

    public function test_create_admin_command_super_admin_flag(): void
    {
        $exit = Artisan::call('applymate:create-admin', [
            '--name' => 'Root Admin',
            '--email' => 'root@example.com',
            '--password' => 'Correct-Horse-Battery-1!',
            '--super-admin' => true,
        ]);

        $this->assertSame(Command::SUCCESS, $exit);

        $user = User::where('email', 'root@example.com')->firstOrFail();
        $this->assertTrue($user->hasRole('super-admin'));
        $this->assertTrue($user->isSuperAdmin());
    }

    public function test_create_admin_command_rejects_duplicate_email(): void
    {
        $args = [
            '--name' => 'Dup Admin',
            '--email' => 'dup@example.com',
            '--password' => 'Correct-Horse-Battery-1!',
        ];

        $this->assertSame(Command::SUCCESS, Artisan::call('applymate:create-admin', $args));
        $this->assertSame(Command::FAILURE, Artisan::call('applymate:create-admin', $args));
        $this->assertSame(1, User::where('email', 'dup@example.com')->count());
    }

    public function test_create_admin_command_reads_password_from_env(): void
    {
        putenv('APPLYMATE_ADMIN_PASSWORD=Env-Provided-Secret-1!');
        $_ENV['APPLYMATE_ADMIN_PASSWORD'] = 'Env-Provided-Secret-1!';
        $_SERVER['APPLYMATE_ADMIN_PASSWORD'] = 'Env-Provided-Secret-1!';

        try {
            $exit = Artisan::call('applymate:create-admin', [
                '--name' => 'Env Admin',
                '--email' => 'env-admin@example.com',
            ]);
        } finally {
            putenv('APPLYMATE_ADMIN_PASSWORD');
            unset($_ENV['APPLYMATE_ADMIN_PASSWORD'], $_SERVER['APPLYMATE_ADMIN_PASSWORD']);
        }

        $this->assertSame(Command::SUCCESS, $exit);
        $user = User::where('email', 'env-admin@example.com')->firstOrFail();
        $this->assertTrue(Hash::check('Env-Provided-Secret-1!', $user->password));
    }
}
