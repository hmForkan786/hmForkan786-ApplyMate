<?php

namespace App\Services;

use App\Models\Role;
use App\Models\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Validation\ValidationException;

/** Business rules for admin user management. Authorization is enforced by policies. */
class UserManagementService
{
    /** @param array<string, mixed> $data */
    public function create(array $data, ?string $roleName): User
    {
        return DB::transaction(function () use ($data, $roleName): User {
            $user = User::create([
                'name' => $data['name'],
                'email' => $data['email'],
                'password' => $data['password'],
            ]);

            $this->syncRole($user, $roleName ?? 'user');

            return $user->load('roles');
        });
    }

    /** @param array<string, mixed> $data */
    public function update(User $target, array $data): User
    {
        $target->fill($data);
        $target->save();

        return $target->load('roles');
    }

    public function setSuspended(User $target, bool $suspended): void
    {
        DB::transaction(function () use ($target, $suspended): void {
            if ($suspended && $target->isSuperAdmin()) {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            $target->update(['suspended_at' => $suspended ? now() : null]);
        });
    }

    public function delete(User $target): void
    {
        DB::transaction(function () use ($target): void {
            if ($target->isSuperAdmin()) {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            $target->delete();
        });
    }

    public function assignRole(User $target, string $roleName): void
    {
        DB::transaction(function () use ($target, $roleName): void {
            $role = Role::where('name', $roleName)->firstOrFail();

            if ($target->isSuperAdmin() && $roleName !== 'super-admin') {
                $this->assertAnotherActiveSuperAdmin($target);
            }

            $target->roles()->sync([$role->id]);
            $target->update([
                'is_admin' => in_array($roleName, ['admin', 'super-admin'], true),
            ]);
            $target->load('roles');
        });
    }

    private function syncRole(User $user, string $roleName): void
    {
        $role = Role::where('name', $roleName)->firstOrFail();
        $user->roles()->sync([$role->id]);
        $user->update([
            'is_admin' => in_array($roleName, ['admin', 'super-admin'], true),
        ]);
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
