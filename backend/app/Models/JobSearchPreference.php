<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class JobSearchPreference extends Model
{
    protected $fillable = [
        'user_id',
        'countries',
        'titles',
        'keywords',
        'remote_types',
        'employment_types',
        'min_salary',
        'salary_currency',
        'experience_level',
        'industries',
        'sponsorship_preference',
        'min_match_score',
    ];

    protected function casts(): array
    {
        return [
            'countries' => 'array',
            'titles' => 'array',
            'keywords' => 'array',
            'remote_types' => 'array',
            'employment_types' => 'array',
            'industries' => 'array',
            'min_salary' => 'integer',
            'min_match_score' => 'integer',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }
}
