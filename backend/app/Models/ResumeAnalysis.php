<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class ResumeAnalysis extends Model
{
    protected $fillable = [
        'user_id',
        'resume_id',
        'status',
        'extracted',
        'profile_gaps',
        'suggestions',
        'duration_ms',
    ];

    protected function casts(): array
    {
        return [
            'extracted' => 'array',
            'profile_gaps' => 'array',
            'suggestions' => 'array',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function resume(): BelongsTo
    {
        return $this->belongsTo(Resume::class);
    }
}
