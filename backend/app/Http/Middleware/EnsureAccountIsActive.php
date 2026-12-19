<?php

namespace App\Http\Middleware;

use App\Models\User;
use Closure;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Symfony\Component\HttpFoundation\Response;

/**
 * Fail-closed suspension gate for authenticated API routes.
 *
 * Suspending an account takes effect immediately: any existing browser
 * session is invalidated and any personal access token is revoked. A 401 is
 * returned (not 403) so first-party API clients treat the account exactly
 * like an ended session and return to the login screen.
 */
class EnsureAccountIsActive
{
    public function handle(Request $request, Closure $next): Response
    {
        // This middleware is appended to the API group, which runs before the
        // route's auth:sanctum middleware. Resolve the same guard explicitly so
        // suspended cookie sessions and bearer tokens are both caught before
        // any controller runs.
        $user = $request->user();

        if (! $user instanceof User) {
            $user = Auth::guard('sanctum')->user();
        }

        if ($user instanceof User && $user->isSuspended()) {
            if ($request->hasSession()) {
                Auth::guard('web')->logout();
                $request->session()->invalidate();
                $request->session()->regenerateToken();
            }

            $user->tokens()->delete();

            return response()->json([
                'message' => 'This account has been suspended.',
            ], 401);
        }

        return $next($request);
    }
}
