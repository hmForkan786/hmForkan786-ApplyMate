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
}
