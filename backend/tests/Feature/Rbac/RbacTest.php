<?php

namespace Tests\Feature\Rbac;

use App\Models\Permission;
use App\Models\Role;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class RbacTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function login(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function withRole(string $roleName): User
    {
        $user = User::factory()->create();
        $user->roles()->sync([Role::where('name', $roleName)->firstOrFail()->id]);

        return $user;
    }

    private function withPermissions(array $permissions): User
    {
        $user = User::factory()->create();
        $role = Role::create([
            'name' => 'test-' . $user->id,
            'display_name' => 'Test role ' . $user->id,
        ]);
        $role->permissions()->sync(Permission::whereIn('name', $permissions)->pluck('id')->all());
        $user->roles()->sync([$role->id]);

        return $user;
    }

    public function test_default_roles_and_permissions_are_seeded(): void
    {
        foreach (['super-admin', 'admin', 'moderator', 'user'] as $name) {
            $this->assertDatabaseHas('roles', ['name' => $name]);
        }
        $this->assertTrue(Role::where('name', 'super-admin')->firstOrFail()->is_super_admin);
        $this->assertSame(
            collect(config('rbac.permissions'))->sort()->values()->all(),
            Permission::pluck('name')->sort()->values()->all(),
        );
        $this->assertTrue(Role::where('name', 'super-admin')->firstOrFail()->permissions->contains('name', 'roles.delete'));
        $this->assertFalse(Role::where('name', 'user')->firstOrFail()->permissions->contains('name', 'roles.view'));
    }

    public function test_auth_me_returns_authoritative_roles_and_permissions(): void
    {
        $user = $this->withRole('user');
        $this->login($user);

        $response = $this->getJson('/api/v1/auth/me', self::SPA_HEADERS)->assertStatus(200);

        $this->assertSame(['user'], $response->json('user.role_names'));
        $this->assertContains('dashboard.user.view', $response->json('user.permission_names'));
        $this->assertNotContains('roles.view', $response->json('user.permission_names'));
        $this->assertFalse($response->json('user.is_super_admin'));
    }

    public function test_regular_user_cannot_access_admin_apis(): void
    {
        $user = $this->withRole('user');
        $this->login($user);

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/admin/rbac', self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/ai/usage', self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/backups', self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/job-sources', self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_admin_accesses_granted_operations_but_not_ungranted_ones(): void
    {
        $admin = $this->withRole('admin');
        $this->login($admin);

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/admin/rbac', self::SPA_HEADERS)->assertStatus(403);
        $this->postJson('/api/v1/backups/restore', [], self::SPA_HEADERS)->assertStatus(403);
        $this->assertFalse($admin->fresh()->hasPermission('job-sources.delete'));
        $this->assertFalse($admin->fresh()->hasPermission('roles.assign'));
    }

    public function test_moderator_only_accesses_granted_operations(): void
    {
        $moderator = $this->withRole('moderator');
        $this->login($moderator);

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);
        $this->getJson('/api/v1/admin/rbac', self::SPA_HEADERS)->assertStatus(403);
        $this->getJson('/api/v1/backups', self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_user_cannot_assign_roles_or_modify_another_user(): void
    {
        $user = $this->withRole('user');
        $target = User::factory()->create();
        $this->login($user);

        $this->postJson("/api/v1/admin/rbac/users/{$target->id}/roles", [
            'role' => 'admin',
        ], self::SPA_HEADERS)->assertStatus(403);

        $this->patchJson("/api/v1/admin/users/{$target->id}", [
            'name' => 'Hacked',
        ], self::SPA_HEADERS)->assertStatus(403);

        $this->assertDatabaseMissing('users', ['id' => $target->id, 'name' => 'Hacked']);
    }

    public function test_admin_cannot_grant_super_admin_privileges(): void
    {
        // Give the admin the roles.assign permission explicitly, then verify
        // the controller still refuses the protected Super Admin role.
        $admin = $this->withPermissions(['users.view', 'roles.view', 'roles.assign']);
        $target = User::factory()->create();
        $this->login($admin);

        $this->postJson("/api/v1/admin/rbac/users/{$target->id}/roles", [
            'role' => 'super-admin',
        ], self::SPA_HEADERS)->assertStatus(403);

        $this->assertDatabaseMissing('role_user', [
            'user_id' => $target->id,
            'role_id' => Role::where('name', 'super-admin')->firstOrFail()->id,
        ]);
    }

    public function test_admin_cannot_change_own_role(): void
    {
        $super = $this->withRole('super-admin');
        $this->login($super);

        $this->postJson("/api/v1/admin/rbac/users/{$super->id}/roles", [
            'role' => 'user',
        ], self::SPA_HEADERS)->assertStatus(403);

        $this->assertTrue($super->fresh()->hasRole('super-admin'));
    }

    public function test_super_admin_can_manage_roles_and_permissions(): void
    {
        $super = $this->withRole('super-admin');
        $target = User::factory()->create();
        $this->login($super);

        $this->getJson('/api/v1/admin/rbac', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('can_manage', true);

        $moderatorRoleId = Role::where('name', 'moderator')->firstOrFail()->id;
        $this->putJson("/api/v1/admin/rbac/roles/{$moderatorRoleId}/permissions", [
            'permissions' => ['dashboard.user.view', 'jobs.view'],
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->postJson("/api/v1/admin/rbac/users/{$target->id}/roles", [
            'role' => 'moderator',
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->assertTrue($target->fresh()->hasRole('moderator'));
        $this->assertSame(
            ['dashboard.user.view', 'jobs.view'],
            Role::where('name', 'moderator')->firstOrFail()->permissions()->pluck('name')->sort()->values()->all(),
        );
    }

    public function test_permission_revocation_takes_effect_on_subsequent_requests(): void
    {
        $user = $this->withPermissions(['users.view']);
        $this->login($user);
        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);

        Permission::where('name', 'users.view')->firstOrFail()->roles()->detach(
            $user->roles()->first()->id
        );
        $this->app['auth']->forgetGuards();

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(403);
    }
}
