<?php

namespace App\Policies;

use App\Models\User;

class UserPolicy
{
    public function create(User $user): bool
    {
        return $user->hasPermission('users.create');
    }

    public function viewAny(User $user): bool
    {
        return $user->hasPermission('users.view');
    }

    public function view(User $user, User $target): bool
    {
        return $user->id === $target->id || $user->hasPermission('users.view');
    }

    public function update(User $user, User $target): bool
    {
        if ($target->isSuperAdmin() && ! $user->isSuperAdmin()) {
            return false;
        }

        return $user->id === $target->id
            ? $user->hasPermission('profile.manage.own')
            : $user->hasPermission('users.update');
    }

    public function delete(User $user, User $target): bool
    {
        return $user->id !== $target->id
            && $user->hasPermission('users.delete')
            && ($user->isSuperAdmin() || ! $target->isSuperAdmin());
    }

    public function suspend(User $user, User $target): bool
    {
        return $user->id !== $target->id
            && $user->hasPermission('users.suspend')
            && ($user->isSuperAdmin() || ! $target->isSuperAdmin());
    }

    public function restore(User $user, User $target): bool
    {
        return $user->id !== $target->id
            && $user->hasPermission('users.restore')
            && ($user->isSuperAdmin() || ! $target->isSuperAdmin());
    }

    /** Only a Super Admin may change roles, including privileged roles. */
    public function assignRoles(User $user, User $target): bool
    {
        return $user->isSuperAdmin();
    }
}
