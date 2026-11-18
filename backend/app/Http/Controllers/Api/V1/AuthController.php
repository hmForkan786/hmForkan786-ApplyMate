<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\User;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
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

        $data = $request->validate([
            'name' => ['required', 'string', 'max:255'],
            'email' => ['required', 'string', 'lowercase', 'email', 'max:255', 'unique:users'],
            'password' => ['required', 'string', Password::defaults(), 'confirmed'],
        ]);

        $user = User::create($data);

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
