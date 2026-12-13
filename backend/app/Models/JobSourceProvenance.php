<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class JobSourceProvenance extends Model
{
    protected $fillable = ['user_id', 'job_listing_id', 'job_source_id', 'original_source_url',
        'original_job_url', 'source_job_external_id', 'discovered_at', 'last_checked_at',
        'extraction_method', 'adapter_version', 'evidence_reference', 'extraction_status'];

    protected function casts(): array
    {
        return ['discovered_at' => 'datetime', 'last_checked_at' => 'datetime'];
    }
}
