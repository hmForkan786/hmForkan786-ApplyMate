<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Requests\AssignUserRoleRequest;
use App\Http\Requests\StoreUserRequest;
use App\Http\Requests\UpdateUserRequest;
use App\Http\Resources\UserResource;
use App\Models\User;
use App\Services\UserManagementService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\AnonymousResourceCollection;
use Illuminate\Support\Facades\Gate;

/** Admin user-management endpoints. All operations are policy-checked. */
class UserManagementController extends Controller
{
    public function __construct(private UserManagementService $users) {}

    public function index(Request $request): AnonymousResourceCollection
    {
        Gate::authorize('viewAny', User::class);

        $filters = $request->validate([
            'search' => ['nullable', 'string', 'max:120'],
            'role' => ['nullable', 'string', 'exists:roles,name'],
            'status' => ['nullable', 'string', 'in:active,suspended,all'],
            'per_page' => ['nullable', 'integer', 'min:1', 'max:100'],
        ]);

        $query = User::query()->with('roles');

        if (! empty($filters['search'])) {
            $term = '%' . addcslashes($filters['search'], '%_\\') . '%';
            $query->where(fn ($q) => $q->where('name', 'like', $term)->orWhere('email', 'like', $term));
        }
        if (! empty($filters['role'])) {
            $query->whereHas('roles', fn ($q) => $q->where('roles.name', $filters['role']));
        }
        if (($filters['status'] ?? 'all') === 'active') {
            $query->whereNull('suspended_at');
        }
        if (($filters['status'] ?? 'all') === 'suspended') {
            $query->whereNotNull('suspended_at');
        }

        $users = $query->orderBy('id')->paginate($filters['per_page'] ?? 15);

        return UserResource::collection($users);
    }

    public function show(User $user): UserResource
    {
        Gate::authorize('view', $user);

        return new UserResource($user->load('roles'));
    }

    public function store(StoreUserRequest $request): JsonResponse
    {
        $user = $this->users->create($request->validated(), $request->input('role'));

        return (new UserResource($user))->response()->setStatusCode(201);
    }

    public function update(UpdateUserRequest $request, User $user): UserResource
    {
        return new UserResource($this->users->update($user, $request->validated()));
    }

    public function suspend(User $user): JsonResponse
    {
        Gate::authorize('suspend', $user);
        $this->users->setSuspended($user, true);

        return response()->json(['message' => 'User suspended.', 'user_id' => $user->id]);
    }

    public function restore(User $user): JsonResponse
    {
        Gate::authorize('restore', $user);
        $this->users->setSuspended($user, false);

        return response()->json(['message' => 'User restored.', 'user_id' => $user->id]);
    }

    public function assignRole(AssignUserRoleRequest $request, User $user): UserResource
    {
        $this->users->assignRole($user, $request->input('role'));

        return new UserResource($user->load('roles'));
    }

    public function destroy(User $user): JsonResponse
    {
        Gate::authorize('delete', $user);
        $this->users->delete($user);

        return response()->json(['message' => 'User deleted.', 'user_id' => $user->id]);
    }
}
