<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class Profile extends Model
{
    use HasFactory;

    protected $fillable = [
        'user_id',
        'phone',
        'location',
        'country',
        'summary',
        'skills',
        'headline',
        'preferred_locations',
        'linkedin_url',
        'portfolio_url',
        'website_url',
        'work_authorization',
        'relocation_willing',
        'dealbreakers',
        'ai_consent',
    ];

    protected function casts(): array
    {
        return [
            'skills' => 'array',
            'preferred_locations' => 'array',
            'work_authorization' => 'array',
            'dealbreakers' => 'array',
            'ai_consent' => 'array',
            'relocation_willing' => 'boolean',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }
}
