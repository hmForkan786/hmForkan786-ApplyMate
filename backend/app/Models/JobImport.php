<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class JobImport extends Model
{
    use HasFactory;

    protected $fillable = [
        'job_source_id',
        'status',
        'imported_count',
        'updated_count',
        'duplicate_count',
        'skipped_count',
        'validation_failed_count',
        'error_count',
        'errors',
        'error_categories',
        'duration_ms',
        'started_at',
        'finished_at',
    ];

    protected function casts(): array
    {
        return [
            'errors' => 'array',
            'error_categories' => 'array',
            'started_at' => 'datetime',
            'finished_at' => 'datetime',
        ];
    }

    public function jobSource(): BelongsTo
    {
        return $this->belongsTo(JobSource::class);
    }
}
