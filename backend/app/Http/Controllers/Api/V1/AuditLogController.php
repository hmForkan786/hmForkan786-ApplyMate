<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\AuditLog;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class AuditLogController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'event' => ['nullable', 'string', 'max:64'],
            'per_page' => ['nullable', 'integer', 'min:1', 'max:100'],
        ]);

        $logs = AuditLog::query()
            ->when(! empty($validated['event']), fn ($query) => $query->where('event', $validated['event']))
            ->latest('id')
            ->paginate((int) ($validated['per_page'] ?? 50))
            ->through(fn (AuditLog $log) => [
                'id' => $log->id,
                'event' => $log->event,
                'actor_email' => $log->actor_email,
                'subject_type' => $log->subject_type,
                'subject_id' => $log->subject_id,
                'context' => $log->context,
                'ip' => $log->ip,
                'created_at' => $log->created_at?->toIso8601String(),
            ]);

        $events = AuditLog::query()->select('event')->distinct()->orderBy('event')->pluck('event');

        return response()->json(['data' => $logs, 'events' => $events]);
    }
}
