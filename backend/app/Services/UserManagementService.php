<?php

namespace App\Services;

use App\Models\Role;
use App\Models\User;
use App\Services\AuditLogger;
use Illuminate\Auth\Access\AuthorizationException;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Illuminate\Validation\ValidationException;

/** Business rules for admin user management. Authorization is enforced by policies. */
class UserManagementService
{
    /** @param array<string, mixed> $data */
    public function create(array $data, ?string $roleName, ?User $actor = null): User
    {
        return DB::transaction(function () use ($data, $roleName, $actor): User {
            $user = User::create([
                'name' => $data['name'],
                'email' => $data['email'],
                'password' => $data['password'],
            ]);

            $this->syncRole($user, $roleName ?? 'user', $actor);
            AuditLogger::record('user.created', $user, ['role' => $roleName ?? 'user']);

            return $user->load('roles');
        });
    }

    /** @param array<string, mixed> $data */
    public function update(User $target, array $data): User
    {
        $target->fill($data);
        $target->save();
        AuditLogger::record('user.updated', $target, ['fields' => array_values(array_keys($data))]);

        return $target->load('roles');
    }

    public function setSuspended(User $target, bool $suspended): void
    {
        DB::transaction(function () use ($target, $suspended): void {
            if ($suspended && $target->isSuperAdmin()) {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            // Privileged account state is never mass-assignable.
            $target->forceFill(['suspended_at' => $suspended ? now() : null])->save();

            if ($suspended) {
                $this->revokeSessionsAndTokens($target);
            }

            AuditLogger::record($suspended ? 'user.suspended' : 'user.restored', $target);
        });
    }

    public function delete(User $target): void
    {
        DB::transaction(function () use ($target): void {
            if ($target->isSuperAdmin()) {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            AuditLogger::record('user.deleted', $target, ['email' => $target->email]);
            $target->delete();
        });
    }

    public function assignRole(User $target, string $roleName, ?User $actor = null): void
    {
        DB::transaction(function () use ($target, $roleName, $actor): void {
            $role = Role::where('name', $roleName)->firstOrFail();
            $this->assertRoleMayBeAssigned($role, $actor);

            if ($target->isSuperAdmin() && $roleName !== 'super-admin') {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            $target->roles()->sync([$role->id]);
            $target->forceFill([
                'is_admin' => in_array($roleName, ['admin', 'super-admin'], true),
            ])->save();
            AuditLogger::record('user.role_changed', $target, ['role' => $roleName]);
            $target->load('roles');
        });
    }

    private function syncRole(User $user, string $roleName, ?User $actor = null): void
    {
        $role = Role::where('name', $roleName)->firstOrFail();
        $this->assertRoleMayBeAssigned($role, $actor);
        $user->roles()->sync([$role->id]);
        $user->forceFill([
            'is_admin' => in_array($roleName, ['admin', 'super-admin'], true),
        ])->save();
    }

    private function assertRoleMayBeAssigned(Role $role, ?User $actor): void
    {
        $actor ??= auth()->user();

        if (($role->is_super_admin || in_array($role->name, ['admin', 'super-admin'], true))
            && (! $actor instanceof User || ! $actor->isSuperAdmin())) {
            throw new AuthorizationException('Only a Super Admin may assign this role.');
        }
    }

    private function revokeSessionsAndTokens(User $target): void
    {
        if (Schema::hasTable('sessions')) {
            DB::table('sessions')->where('user_id', $target->id)->delete();
        }

        if (Schema::hasTable('personal_access_tokens')) {
            DB::table('personal_access_tokens')
                ->where('tokenable_type', $target->getMorphClass())
                ->where('tokenable_id', $target->id)
                ->delete();
        }
    }

    private function assertAnotherActiveSuperAdmin(User $target): void
    {
        $others = User::whereHas('roles', fn ($query) => $query->where('roles.name', 'super-admin'))
            ->whereNull('suspended_at')
            ->where('id', '!=', $target->id)
            ->count();

        if ($others < 1) {
            throw ValidationException::withMessages([
                'user' => ['Cannot deactivate or remove the last active Super Admin.'],
            ]);
        }
    }
}
