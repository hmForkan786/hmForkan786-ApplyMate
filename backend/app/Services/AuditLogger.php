<?php

namespace App\Services;

use App\Models\AuditLog;
use App\Models\User;
use Illuminate\Database\Eloquent\Model;

/**
 * Append-only administrative audit trail. Callers pass only identifiers and
 * non-secret summaries (names, counts, changed keys) — never passwords,
 * tokens or credential values.
 */
class AuditLogger
{
    /** @param array<string, mixed> $context */
    public static function record(string $event, ?Model $subject = null, array $context = [], ?User $actor = null): void
    {
        $actor ??= request()->user();

        AuditLog::create([
            'actor_user_id' => $actor?->id,
            'actor_email' => $actor?->email,
            'event' => mb_substr($event, 0, 64),
            'subject_type' => $subject ? class_basename($subject) : null,
            'subject_id' => $subject ? (string) $subject->getKey() : null,
            'context' => $context === [] ? null : $context,
            'ip' => request()?->ip(),
        ]);
    }
}
