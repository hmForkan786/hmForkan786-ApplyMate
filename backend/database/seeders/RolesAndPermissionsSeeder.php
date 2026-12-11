<?php

namespace Database\Seeders;

use App\Models\Permission;
use App\Models\Role;
use Illuminate\Database\Seeder;

/**
 * Idempotent RBAC defaults, driven entirely by config/rbac.php.
 *
 * Safe to run any number of times (php artisan db:seed): permissions and
 * roles are firstOrCreate()-ed by their unique names and role grants are
 * sync()ed to the configured catalogue, so re-runs converge to the same
 * state instead of duplicating rows or failing on unique constraints.
 *
 * The data migration 2026_12_04_100001_seed_rbac_defaults performs the same
 * seeding at migrate time for fresh installs; this seeder exists so the
 * catalogue can be re-applied explicitly after config changes.
 */
class RolesAndPermissionsSeeder extends Seeder
{
    public function run(): void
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
    }
}
