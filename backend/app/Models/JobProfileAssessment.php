<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class JobProfileAssessment extends Model
{
    use HasFactory;

    protected $fillable = ['user_id', 'job_listing_id', 'score', 'recommendation', 'breakdown', 'matched', 'missing', 'provenance'];

    protected function casts(): array
    {
        return ['breakdown' => 'array', 'matched' => 'array', 'missing' => 'array', 'provenance' => 'array'];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function job(): BelongsTo
    {
        return $this->belongsTo(JobListing::class, 'job_listing_id');
    }
}
