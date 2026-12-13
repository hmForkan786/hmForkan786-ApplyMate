<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\Relations\HasOne;

/**
 * A per-user, read-only Gmail connection.
 *
 * Tokens are persisted with Laravel's encrypted cast so raw OAuth material
 * never appears in the database, logs or API responses. Only the read-only
 * gmail.readonly scope is requested; no send/modify scope is used.
 */
class EmailAccountConnection extends Model
{
    protected $fillable = [
        'user_id',
        'provider',
        'email_address',
        'status',
        'tokens',
        'scope',
        'history_id',
        'token_expires_at',
        'last_synced_at',
        'last_error',
        'disconnected_at',
    ];

    protected $hidden = ['tokens'];

    protected function casts(): array
    {
        return [
            'tokens' => 'encrypted:array',
            'token_expires_at' => 'datetime',
            'last_synced_at' => 'datetime',
            'disconnected_at' => 'datetime',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function messages(): HasMany
    {
        return $this->hasMany(EmailMessage::class);
    }

    public function syncState(): HasOne
    {
        return $this->hasOne(EmailSyncState::class);
    }

    public function isConnected(): bool
    {
        return $this->status === 'connected' && is_array($this->tokens);
    }
}
