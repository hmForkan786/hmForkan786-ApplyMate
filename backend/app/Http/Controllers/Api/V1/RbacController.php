<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Permission;
use App\Models\Role;
use App\Models\User;
use App\Services\AuditLogger;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

/** Super-Admin-only role and permission administration. */
class RbacController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        return response()->json([
            'roles' => Role::with('permissions')->orderBy('name')->get()->map(fn (Role $role) => [
                'id' => $role->id,
                'name' => $role->name,
                'display_name' => $role->display_name,
                'is_super_admin' => (bool) $role->is_super_admin,
                'permissions' => $role->permissions->pluck('name')->all(),
            ]),
            'permissions' => Permission::orderBy('name')->pluck('name')->all(),
            'can_manage' => $request->user()->isSuperAdmin(),
        ]);
    }

    public function updateRolePermissions(Role $role, Request $request): JsonResponse
    {
        $actor = $request->user();

        // Privileged operations require Super Admin, never plain Admin.
        if (! $actor->isSuperAdmin() || $role->is_super_admin) {
            abort(403, 'Forbidden.');
        }

        $data = $request->validate([
            'permissions' => ['required', 'array'],
            'permissions.*' => ['string', 'exists:permissions,name'],
        ]);

        $role->permissions()->sync(
            Permission::whereIn('name', $data['permissions'])->pluck('id')->all()
        );
        AuditLogger::record('rbac.role_permissions_updated', $role, ['permissions' => array_values($data['permissions'])]);

        return response()->json([
            'message' => 'Role permissions updated.',
            'role' => $role->name,
            'permissions' => $role->permissions()->pluck('name')->all(),
        ]);
    }

    public function assignRole(User $user, Request $request): JsonResponse
    {
        $actor = $request->user();

        if (! $actor->isSuperAdmin() || $actor->id === $user->id) {
            abort(403, 'Forbidden.');
        }

        $data = $request->validate([
            'role' => ['required', 'string', 'exists:roles,name'],
        ]);

        $role = Role::where('name', $data['role'])->firstOrFail();
        if ($role->is_super_admin) {
            abort(403, 'Super Admin role cannot be assigned.');
        }

        $user->roles()->sync([$role->id]);
        $user->is_admin = in_array($role->name, ['admin'], true);
        $user->save();
        AuditLogger::record('rbac.role_assigned', $user, ['role' => $role->name]);

        return response()->json([
            'message' => 'Role assigned.',
            'user_id' => $user->id,
            'role' => $role->name,
        ]);
    }
}
