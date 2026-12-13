<?php

use App\Models\Permission;
use App\Models\Role;
use Illuminate\Database\Migrations\Migration;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{
    public function up(): void
    {
        foreach (config('rbac.permissions', []) as $name) {
            Permission::firstOrCreate(['name' => $name], ['description' => $name]);
        }

        foreach (config('rbac.role_permissions', []) as $name => $grants) {
            $role = Role::firstOrCreate(
                ['name' => $name],
                [
                    'display_name' => ucwords(str_replace('-', ' ', $name)),
                    'is_super_admin' => $name === 'super-admin',
                ],
            );

            if ($grants === ['*']) {
                $role->permissions()->sync(Permission::pluck('id')->all());
                continue;
            }

            $role->permissions()->sync(
                Permission::whereIn('name', $grants)->pluck('id')->all()
            );
        }

        // Grant every authenticated user the base user role. This does not
        // modify credentials or privileged roles; it only establishes the
        // least-privilege default for accounts created before RBAC existed.
        $userRole = Role::where('name', 'user')->first();
        if ($userRole) {
            foreach (DB::table('users')->pluck('id') as $userId) {
                DB::table('role_user')->insertOrIgnore([
                    'user_id' => $userId,
                    'role_id' => $userRole->id,
                ]);
            }
        }
    }

    public function down(): void
    {
        foreach (array_keys(config('rbac.role_permissions', [])) as $name) {
            $role = Role::where('name', $name)->first();
            if ($role) {
                $role->permissions()->detach();
            }
        }

        Role::whereIn('name', array_keys(config('rbac.role_permissions', [])))->delete();
        Permission::whereIn('name', config('rbac.permissions', []))->delete();
    }
};
