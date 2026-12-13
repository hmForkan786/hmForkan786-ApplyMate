<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class EligibilityAssessment extends Model
{
    protected $fillable = [
        'user_id',
        'job_listing_id',
        'resume_id',
        'resume_analysis_id',
        'status',
        'score',
        'data',
        'provenance',
    ];

    protected function casts(): array
    {
        return [
            'data' => 'array',
            'provenance' => 'array',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function jobListing(): BelongsTo
    {
        return $this->belongsTo(JobListing::class);
    }

    public function resume(): BelongsTo
    {
        return $this->belongsTo(Resume::class);
    }

    public function resumeAnalysis(): BelongsTo
    {
        return $this->belongsTo(ResumeAnalysis::class);
    }
}
