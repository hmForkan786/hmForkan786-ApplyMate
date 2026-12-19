<?php

namespace App\Http\Middleware;

use App\Models\User;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** Deny-by-default permission check for API routes. */
class EnsurePermission
{
    public function handle(Request $request, Closure $next, string $permission): Response
    {
        $user = $request->user();

        if (! $user instanceof User || $user->isSuspended() || ! $user->hasPermission($permission)) {
            abort(403, 'Forbidden.');
        }

        return $next($request);
    }
}
