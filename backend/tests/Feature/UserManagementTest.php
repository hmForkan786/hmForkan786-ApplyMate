<?php

namespace Tests\Feature;

use App\Models\Role;
use App\Models\User;
use App\Services\UserManagementService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Validation\ValidationException;
use Tests\TestCase;

class UserManagementTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function withRole(string $roleName, array $attributes = []): User
    {
        $user = User::factory()->create(array_merge([
            'is_admin' => in_array($roleName, ['admin', 'super-admin'], true),
        ], $attributes));
        $user->roles()->sync([Role::where('name', $roleName)->firstOrFail()->id]);

        return $user;
    }

    private function login(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function newUserData(array $overrides = []): array
    {
        return array_merge([
            'name' => 'Managed User',
            'email' => 'managed-' . uniqid() . '@example.test',
            'password' => 'Password123!',
            'password_confirmation' => 'Password123!',
        ], $overrides);
    }

    public function test_unauthenticated_requests_are_rejected(): void
    {
        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(401);
        $this->postJson('/api/v1/admin/users', $this->newUserData(), self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_ordinary_user_cannot_access_user_management_apis(): void
    {
        $this->login($this->withRole('user'));

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(403);
        $this->postJson('/api/v1/admin/users', $this->newUserData(), self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_moderator_only_performs_explicitly_granted_actions(): void
    {
        $this->login($this->withRole('moderator'));
        $target = $this->withRole('user');

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);
        $this->patchJson("/api/v1/admin/users/{$target->id}", ['name' => 'Moderator Edited'], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson('/api/v1/admin/users', $this->newUserData(), self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/admin/users/{$target->id}/suspend", [], self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/admin/users/{$target->id}/role", ['role' => 'admin'], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_admin_access_follows_assigned_permissions(): void
    {
        $this->login($this->withRole('admin'));
        $target = $this->withRole('user');
        $super = $this->withRole('super-admin');

        $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);
        $created = $this->postJson('/api/v1/admin/users', $this->newUserData(['role' => 'user']), self::SPA_HEADERS);
        $created->assertStatus(201);
        $this->patchJson("/api/v1/admin/users/{$target->id}", ['name' => 'Admin Edited'], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson("/api/v1/admin/users/{$target->id}/suspend", [], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson("/api/v1/admin/users/{$target->id}/restore", [], self::SPA_HEADERS)->assertStatus(200);
        $this->assertFalse($target->fresh()->hasPermission('users.suspend'));

        // Admin cannot assign roles or modify a Super Admin account.
        $this->postJson("/api/v1/admin/users/{$target->id}/role", ['role' => 'admin'], self::SPA_HEADERS)->assertStatus(403);
        $this->patchJson("/api/v1/admin/users/{$super->id}", ['name' => 'Hacked'], self::SPA_HEADERS)->assertStatus(403);
        $this->postJson("/api/v1/admin/users/{$super->id}/suspend", [], self::SPA_HEADERS)->assertStatus(403);

        // Admin cannot mint a privileged account either.
        $this->postJson('/api/v1/admin/users', $this->newUserData(['role' => 'admin']), self::SPA_HEADERS)->assertStatus(403);
        $this->postJson('/api/v1/admin/users', $this->newUserData(['role' => 'super-admin']), self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_super_admin_can_perform_authorized_operations(): void
    {
        $this->login($this->withRole('super-admin'));
        $target = $this->withRole('user');

        $created = $this->postJson('/api/v1/admin/users', $this->newUserData(['role' => 'moderator']), self::SPA_HEADERS);
        $created->assertStatus(201)->assertJsonPath('data.roles.0', 'moderator');

        $this->patchJson("/api/v1/admin/users/{$target->id}", ['name' => 'Super Edited'], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson("/api/v1/admin/users/{$target->id}/suspend", [], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson("/api/v1/admin/users/{$target->id}/restore", [], self::SPA_HEADERS)->assertStatus(200);
        $this->postJson("/api/v1/admin/users/{$target->id}/role", ['role' => 'admin'], self::SPA_HEADERS)->assertStatus(200);

        $this->assertTrue($target->fresh()->hasRole('admin'));
        $this->assertNull($target->fresh()->suspended_at);
    }

    public function test_user_listing_and_pagination_work(): void
    {
        $this->login($this->withRole('super-admin'));
        for ($i = 0; $i < 20; $i++) {
            $this->withRole('user', ['email' => "page{$i}@example.test"]);
        }

        $response = $this->getJson('/api/v1/admin/users?per_page=5&page=2', self::SPA_HEADERS);
        $response->assertStatus(200)
            ->assertJsonPath('meta.per_page', 5)
            ->assertJsonPath('meta.current_page', 2)
            ->assertJsonCount(5, 'data');
        $this->assertGreaterThanOrEqual(21, $response->json('meta.total'));
    }

    public function test_search_and_filters_work(): void
    {
        $this->login($this->withRole('super-admin'));
        $this->withRole('user', ['name' => 'Searchable Name', 'email' => 'searchable@example.test']);
        $moderator = $this->withRole('moderator', ['email' => 'moderator-filter@example.test']);
        $suspended = $this->withRole('user', ['email' => 'suspended-filter@example.test']);
        $suspended->forceFill(['suspended_at' => now()])->save();

        $this->getJson('/api/v1/admin/users?search=searchable', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonCount(1, 'data')
            ->assertJsonPath('data.0.email', 'searchable@example.test');
        $this->getJson('/api/v1/admin/users?role=moderator', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('data.0.email', 'moderator-filter@example.test');
        $this->getJson('/api/v1/admin/users?status=suspended', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('data.0.email', 'suspended-filter@example.test');
    }

    public function test_user_creation_validates_input_and_rejects_duplicate_email(): void
    {
        $this->login($this->withRole('super-admin'));

        $this->postJson('/api/v1/admin/users', [], self::SPA_HEADERS)->assertStatus(422)
            ->assertJsonValidationErrors(['name', 'email', 'password']);
        $this->postJson('/api/v1/admin/users', $this->newUserData(), self::SPA_HEADERS)->assertStatus(201);
        $this->postJson('/api/v1/admin/users', $this->newUserData(['email' => User::first()->email]), self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors(['email']);
    }

    public function test_profile_updates_work(): void
    {
        $this->login($this->withRole('super-admin'));
        $target = $this->withRole('user');

        $this->patchJson("/api/v1/admin/users/{$target->id}", [
            'name' => 'Updated Name',
            'email' => 'updated-' . $target->id . '@example.test',
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('data.name', 'Updated Name');

        $this->assertDatabaseHas('users', ['id' => $target->id, 'name' => 'Updated Name']);
    }

    public function test_unauthorized_role_escalation_is_rejected(): void
    {
        $user = $this->withRole('user');
        $this->login($user);

        $this->patchJson("/api/v1/admin/users/{$user->id}", [
            'role' => 'super-admin',
            'is_admin' => true,
        ], self::SPA_HEADERS)->assertStatus(403);

        $this->assertFalse($user->fresh()->hasRole('super-admin'));
        $this->assertFalse((bool) $user->fresh()->is_admin);
    }

    public function test_account_activation_and_deactivation_work(): void
    {
        $this->login($this->withRole('super-admin'));
        $target = $this->withRole('user');

        $this->postJson("/api/v1/admin/users/{$target->id}/suspend", [], self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertNotNull($target->fresh()->suspended_at);

        $this->getJson('/api/v1/admin/users?status=suspended', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('data.0.status', 'suspended');

        $this->postJson("/api/v1/admin/users/{$target->id}/restore", [], self::SPA_HEADERS)
            ->assertStatus(200);
        $this->assertNull($target->fresh()->suspended_at);
    }

    public function test_last_active_super_admin_protection_works(): void
    {
        $super = $this->withRole('super-admin');
        $service = app(UserManagementService::class);

        try {
            $service->setSuspended($super, true);
            $this->fail('Expected last Super Admin protection.');
        } catch (ValidationException $e) {
            $this->assertArrayHasKey('user', $e->errors());
        }

        try {
            $service->delete($super);
            $this->fail('Expected last Super Admin protection.');
        } catch (ValidationException $e) {
            $this->assertArrayHasKey('user', $e->errors());
        }
    }

    public function test_password_hashes_and_sensitive_fields_are_never_returned(): void
    {
        $this->login($this->withRole('super-admin'));

        $response = $this->getJson('/api/v1/admin/users', self::SPA_HEADERS)->assertStatus(200);
        $payload = json_encode($response->json());

        $this->assertStringNotContainsString('password', $payload);
        $this->assertStringNotContainsString('remember_token', $payload);
        $this->assertStringNotContainsString('$2y$', $payload);
        $this->assertStringNotContainsString('is_admin', $payload);
    }
}
