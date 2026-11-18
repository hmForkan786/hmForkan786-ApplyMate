<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

/**
 * User-owned saved job discovery configuration.
 *
 * `criteria` stores validated, structured filter/sort parameters only (no
 * credentials or sensitive configuration). Alerts generate in-app notifications
 * for newly discovered matching jobs using stable deduplication keys.
 */
class SavedSearch extends Model
{
    use HasFactory;

    protected $fillable = [
        'user_id',
        'name',
        'criteria',
        'alerts_enabled',
        'alert_frequency_minutes',
        'last_alerted_at',
    ];

    protected function casts(): array
    {
        return [
            'criteria' => 'array',
            'alerts_enabled' => 'boolean',
            'alert_frequency_minutes' => 'integer',
            'last_alerted_at' => 'datetime',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }
}
