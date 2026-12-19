<?php

namespace App\Providers;

use Illuminate\Support\Facades\Gate;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\ServiceProvider;
use Illuminate\Validation\Rules\Password;

class AppServiceProvider extends ServiceProvider
{
    /**
     * Register any application services.
     */
    public function register(): void
    {
        $this->app->bind(\App\Services\Email\Contracts\GmailApiClientFactory::class, \App\Services\Email\GmailApiClientFactory::class);
    }

    /**
     * Bootstrap any application services.
     */
    public function boot(): void
    {
        Gate::policy(\App\Models\User::class, \App\Policies\UserPolicy::class);

        // Authoritative password policy for registration, admin-created users
        // and any future password change flow. No network-dependent check
        // (uncompromised) is used so the local-first desktop app stays usable
        // offline.
        Password::defaults(static fn (): Password => Password::min(12)
            ->letters()
            ->mixedCase()
            ->numbers()
            ->symbols());

        // Named API rate limiters (config/rate_limits.php). The callback is
        // evaluated per request, so limits are env-configurable and tests can
        // override them via config(). Authenticated requests are keyed by
        // user id so one user cannot exhaust another user's quota; guests
        // (login/register/health probes) fall back to their IP address.
        $key = static fn (\Illuminate\Http\Request $request): string => $request->user()
            ? 'user:'.$request->user()->getKey()
            : 'ip:'.$request->ip();

        \Illuminate\Support\Facades\RateLimiter::for('api', static fn (\Illuminate\Http\Request $request) => \Illuminate\Cache\RateLimiting\Limit::perMinute(
            max(1, (int) config('rate_limits.api_per_minute', 120))
        )->by($key($request)));

        \Illuminate\Support\Facades\RateLimiter::for('api-import', static fn (\Illuminate\Http\Request $request) => \Illuminate\Cache\RateLimiting\Limit::perMinute(
            max(1, (int) config('rate_limits.import_per_minute', 10))
        )->by($key($request)));

        \Illuminate\Support\Facades\RateLimiter::for('api-ai', static fn (\Illuminate\Http\Request $request) => \Illuminate\Cache\RateLimiting\Limit::perMinute(
            max(1, (int) config('rate_limits.ai_per_minute', 30))
        )->by($key($request)));
    }
}
