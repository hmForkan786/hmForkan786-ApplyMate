<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\User;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use App\Services\AuditLogger;
use App\Services\SystemSettingsService;
use Illuminate\Support\Facades\Auth;
use Illuminate\Validation\ValidationException;
use Illuminate\Validation\Rules\Password;

class AuthController extends Controller
{
    /**
     * Register a new user and start an authenticated session.
     */
    public function register(Request $request): JsonResponse
    {
        if (! $request->hasSession()) {
            return $this->sessionRequired();
        }

        if (! SystemSettingsService::registrationEnabled()) {
            return response()->json([
                'message' => 'New account registration is currently disabled by the administrator.',
            ], 403);
        }

        $data = $request->validate([
            'name' => ['required', 'string', 'max:255'],
            'email' => ['required', 'string', 'lowercase', 'email', 'max:255', 'unique:users'],
            'password' => ['required', 'string', Password::defaults(), 'confirmed'],
        ]);

        $user = User::create($data);
        AuditLogger::record('user.registered', $user, ['email' => $user->email], $user);

        Auth::guard('web')->login($user);
        $request->session()->regenerate();

        return response()->json([
            'user' => $user,
            'message' => 'Registration successful.',
        ], 201);
    }

    /**
     * Authenticate the user and start an authenticated session.
     */
    public function login(Request $request): JsonResponse
    {
        if (! $request->hasSession()) {
            return $this->sessionRequired();
        }

        $data = $request->validate([
            'email' => ['required', 'string', 'email'],
            'password' => ['required', 'string'],
        ]);

        if (! Auth::guard('web')->attempt($data, remember: false)) {
            throw ValidationException::withMessages([
                'email' => __('auth.failed'),
            ]);
        }

        $user = Auth::user();

        // Suspended accounts must never obtain a session. The credential check
        // above already succeeded, so revealing the suspension here does not
        // disclose whether the email exists to an attacker without the password.
        if ($user instanceof User && $user->isSuspended()) {
            Auth::guard('web')->logout();
            $request->session()->invalidate();
            $request->session()->regenerateToken();

            return response()->json([
                'message' => 'This account has been suspended.',
            ], 403);
        }

        $request->session()->regenerate();

        return response()->json([
            'user' => Auth::user(),
            'message' => 'Login successful.',
        ]);
    }

    /**
     * Return the currently authenticated user.
     */
    public function me(Request $request): JsonResponse
    {
        return response()->json([
            'user' => $request->user(),
        ]);
    }

    /**
     * End the current session.
     */
    public function logout(Request $request): JsonResponse
    {
        if (! $request->hasSession()) {
            return $this->sessionRequired();
        }

        Auth::guard('web')->logout();

        $request->session()->invalidate();
        $request->session()->regenerateToken();

        return response()->json([
            'message' => 'Logged out.',
        ]);
    }

    /**
     * Authentication for this API is cookie/session based only (Sanctum
     * stateful SPA requests). A request from a non-stateful origin never gets a
     * session started, so reading or regenerating one would fail. Answer
     * deliberately instead: no credentials are checked and no session is
     * created, and CSRF protection is unaffected.
     */
    private function sessionRequired(): JsonResponse
    {
        return response()->json([
            'message' => 'Authentication requires a same-origin browser session.',
        ], 401);
    }
}
