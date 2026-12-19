<?php

namespace App\Http\Middleware;

use App\Support\RuntimeActivity;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * Counts ordinary application requests and rejects new ones during drain.
 * Control routes and health probes are deliberately excluded so Stop evidence
 * is never blocked by the health probe itself.
 */
class TrackRuntimeActivity
{
    private ?string $requestId = null;

    public function handle(Request $request, Closure $next): Response
    {
        // Hosted/cPanel deployments have no desktop Runtime Manager and no
        // drain/exit lifecycle. Skip the per-request activity file writes.
        if (config('runtime.hosted_mode', false)) {
            return $next($request);
        }

        $path = $request->path();
        if (str_starts_with($path, 'api/v1/runtime')
            || in_array($path, ['up', 'api/v1/health'], true)
            || str_starts_with($path, 'sanctum/')) {
            return $next($request);
        }

        // Check before counting so an unavailable or draining store rejects
        // admission without recording a request. This also clears drain/exit
        // state left behind by an interrupted previous start generation.
        if (RuntimeActivity::refreshStartGeneration()) {
            return response()->json([
                'success' => false,
                'error' => 'runtime_draining',
                'retry_after' => 1,
            ], 503);
        }

        $this->requestId = bin2hex(random_bytes(8));
        RuntimeActivity::beginRequest($this->requestId);

        return $next($request);
    }

    public function terminate(Request $request, Response $response): void
    {
        $this->release();
    }

    public function __destruct()
    {
        $this->release();
    }

    private function release(): void
    {
        if ($this->requestId !== null) {
            RuntimeActivity::endRequest($this->requestId);
            $this->requestId = null;
        }
    }
}
