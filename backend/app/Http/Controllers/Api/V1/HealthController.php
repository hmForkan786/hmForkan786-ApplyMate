<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use Illuminate\Http\JsonResponse;

class HealthController extends Controller
{
    /**
     * The application name reported by the health endpoint.
     */
    public const APP_NAME = 'ApplyMate';

    /**
     * The application API version reported by the health endpoint.
     */
    public const APP_VERSION = '1.0.1';

    /**
     * Handle the incoming request.
     */
    public function __invoke(): JsonResponse
    {
        return response()->json([
            'success' => true,
            'app' => self::APP_NAME,
            'version' => self::APP_VERSION,
            'status' => 'healthy',
            'timestamp' => now()->toIso8601String(),
        ]);
    }
}
