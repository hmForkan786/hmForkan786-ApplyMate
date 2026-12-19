<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Support\PhpSelfExit;
use App\Support\RuntimeActivity;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

/**
 * Loopback runtime control API used only by the local Runtime Manager helper.
 * The helper proves possession of a DPAPI-protected credential by sending it
 * in a header; Laravel stores only its SHA-256 digest in non-secret config.
 */
class RuntimeControlController extends Controller
{
    private function authorized(Request $request): bool
    {
        if ($this->hosted()) {
            return false;
        }
        $expected = (string) config('runtime.control_hash', '');
        if ($expected === '') {
            return false;
        }
        $supplied = (string) $request->header('X-Runtime-Control', '');
        if ($supplied === '') {
            return false;
        }
        return hash_equals($expected, hash('sha256', $supplied));
    }

    private function deny(): JsonResponse
    {
        return response()->json(['success' => false, 'error' => 'unauthorized'], 401);
    }

    private function hosted(): bool
    {
        return (bool) config('runtime.hosted_mode', false);
    }

    private function hostedLeaseResponse(?string $clientId = null): JsonResponse
    {
        return response()->json(array_filter([
            'success' => true,
            'client_id' => $clientId,
            'expires_at' => now()->addHour()->timestamp,
        ], static fn ($value): bool => $value !== null));
    }

    public function activity(Request $request): JsonResponse
    {
        if (! $this->authorized($request)) {
            return $this->deny();
        }
        return response()->json(RuntimeActivity::snapshot());
    }

    public function status(Request $request): JsonResponse
    {
        return $this->activity($request);
    }

    public function drain(Request $request): JsonResponse
    {
        if (! $this->authorized($request)) {
            return $this->deny();
        }
        // A previous generation can leave the activity store at exit_requested.
        // Control routes are excluded from request counting, so refresh the
        // generation here before entering drain; otherwise Stop polls forever
        // waiting for a drained state that can never be reached.
        RuntimeActivity::refreshStartGeneration();
        $data = RuntimeActivity::enterDrain();
        return response()->json([
            'status' => $data['state'],
            'accepted' => true,
            'active_requests' => count($data['requests']),
        ]);
    }

    public function exit(Request $request): JsonResponse
    {
        if (! $this->authorized($request)) {
            return $this->deny();
        }
        $snapshot = RuntimeActivity::snapshot();
        if ($snapshot['state'] !== 'drained') {
            return response()->json([
                'success' => false,
                'error' => 'not_drained',
                'active_requests' => $snapshot['active_requests'],
            ], 409);
        }
        $data = RuntimeActivity::requestExit();
        if ($data['state'] === 'exit_requested') {
            // Schedule the event in a shutdown function; never call exit() here.
            PhpSelfExit::schedule();
        }
        return response()->json([
            'status' => $data['state'],
            'accepted' => $data['state'] === 'exit_requested',
        ]);
    }

    public function registerSession(Request $request): JsonResponse
    {
        if ($this->hosted()) {
            return $this->hostedLeaseResponse((string) $request->input('client_id', ''));
        }

        $clientId = (string) $request->input('client_id', '');
        $kind = (string) $request->input('kind', 'dashboard');
        if ($clientId === '' || strlen($clientId) > 64
            || ! preg_match('/^[a-f0-9]{16,64}$/', $clientId)
            || ! in_array($kind, ['dashboard', 'desktop'], true)) {
            return response()->json(['success' => false, 'error' => 'invalid_lease'], 422);
        }
        $data = RuntimeActivity::registerLease($clientId, $kind);
        return response()->json([
            'success' => true,
            'client_id' => $clientId,
            'expires_at' => $data['leases'][$clientId]['expires_at'],
        ]);
    }

    public function heartbeatSession(Request $request): JsonResponse
    {
        if ($this->hosted()) {
            return $this->hostedLeaseResponse();
        }

        $clientId = (string) $request->input('client_id', '');
        if ($clientId === '') {
            return response()->json(['success' => false, 'error' => 'invalid_lease'], 422);
        }
        $data = RuntimeActivity::heartbeat($clientId);
        return response()->json([
            'success' => true,
            'expires_at' => $data['leases'][$clientId]['expires_at'] ?? null,
        ]);
    }

    public function markSessionUnknown(Request $request): JsonResponse
    {
        if ($this->hosted()) {
            return response()->json(['success' => true, 'state' => 'unknown']);
        }

        $clientId = (string) $request->input('client_id', '');
        if ($clientId === '' || strlen($clientId) > 64
            || ! preg_match('/^[a-f0-9]{16,64}$/', $clientId)) {
            return response()->json(['success' => false, 'error' => 'invalid_lease'], 422);
        }
        RuntimeActivity::markLeaseUnknown($clientId);
        return response()->json(['success' => true, 'state' => 'unknown']);
    }

    public function releaseSession(Request $request): JsonResponse
    {
        if ($this->hosted()) {
            return response()->json(['success' => true]);
        }

        $clientId = (string) $request->input('client_id', '');
        if ($clientId === '') {
            return response()->json(['success' => false, 'error' => 'invalid_lease'], 422);
        }
        RuntimeActivity::releaseLease($clientId);
        return response()->json(['success' => true]);
    }
}
