<?php

namespace App\Http\Middleware;

use App\Models\User;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * Legacy admin gate kept for existing routes. It now recognises explicit RBAC
 * admin roles while retaining pre-RBAC is_admin accounts.
 */
class EnsureUserIsAdmin
{
    public function handle(Request $request, Closure $next): Response
    {
        $user = $request->user();

        if (! $user instanceof User
            || $user->isSuspended()
            || ! ($user->hasRole('super-admin') || $user->hasRole('admin')
                || ((bool) $user->is_admin && $user->roles->isEmpty()))
        ) {
            abort(403, 'Forbidden.');
        }

        return $next($request);
    }
}
