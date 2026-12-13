<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class EmailSyncState extends Model
{
    protected $fillable = [
        'email_account_connection_id',
        'status',
        'last_attempt_at',
        'last_success_at',
        'last_error',
        'last_history_id',
        'messages_imported',
        'messages_skipped',
        'rate_limited_until',
    ];

    protected function casts(): array
    {
        return [
            'last_attempt_at' => 'datetime',
            'last_success_at' => 'datetime',
            'rate_limited_until' => 'datetime',
        ];
    }

    public function connection(): BelongsTo
    {
        return $this->belongsTo(EmailAccountConnection::class, 'email_account_connection_id');
    }
}
