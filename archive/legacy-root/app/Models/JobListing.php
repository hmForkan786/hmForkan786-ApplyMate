<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

class JobListing extends Model
{
    use HasFactory;

    protected $fillable = [
        'job_source_id',
        'company_name',
        'company_website',
        'title',
        'location',
        'country',
        'remote_type',
        'employment_type',
        'salary_min',
        'salary_max',
        'salary_currency',
        'salary_period',
        'description',
        'requirements',
        'application_deadline',
        'source_url',
        'url_hash',
        'external_id',
        'sponsorship_status',
        'posted_at',
    ];

    protected function casts(): array
    {
        return [
            'application_deadline' => 'date',
            'posted_at' => 'datetime',
            'salary_min' => 'integer',
            'salary_max' => 'integer',
        ];
    }

    public function source(): BelongsTo
    {
        return $this->belongsTo(JobSource::class, 'job_source_id');
    }

    public function savedBy(): HasMany
    {
        return $this->hasMany(SavedJob::class);
    }
}
