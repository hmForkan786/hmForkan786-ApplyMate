<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

class JobSource extends Model
{
    use HasFactory;

    protected $fillable = [
        'name',
        'type',
        'website',
        'base_url',
        'enabled',
        'config',
        'last_import_status',
        'last_imported_at',
        'last_success_at',
        'error_summary',
        'consecutive_failures',
        'health_status',
        'schedule_enabled',
        'schedule_interval_minutes',
        'next_run_at',
        'user_id',
        'canonical_url',
        'source_category',
        'country_or_region',
        'job_categories',
        'job_types',
        'work_mode_coverage',
        'description',
        'discovery_method',
        'verification_status',
        'integration_method',
        'lifecycle_status',
        'last_successful_sync_at',
        'last_attempted_sync_at',
        'next_scheduled_sync_at',
        'discovered_jobs_count',
        'active_jobs_count',
        'health_status',
        'health_score',
        'user_notes',
        'priority',
    ];

    protected function casts(): array
    {
        return [
            'enabled' => 'boolean',
            'config' => 'array',
            'last_imported_at' => 'datetime',
            'last_success_at' => 'datetime',
            'schedule_enabled' => 'boolean',
            'next_run_at' => 'datetime',
            'job_categories' => 'array',
            'job_types' => 'array',
            'work_mode_coverage' => 'array',
            'last_successful_sync_at' => 'datetime',
            'last_attempted_sync_at' => 'datetime',
            'next_scheduled_sync_at' => 'datetime',
        ];
    }

    public function jobListings(): HasMany
    {
        return $this->hasMany(JobListing::class);
    }

    public function imports(): HasMany
    {
        return $this->hasMany(JobImport::class);
    }

    public function integrations(): HasMany
    {
        return $this->hasMany(SourceIntegration::class);
    }

    public function syncRuns(): HasMany
    {
        return $this->hasMany(SourceSyncRun::class);
    }

    public function healthChecks(): HasMany
    {
        return $this->hasMany(SourceHealthCheck::class);
    }
}
