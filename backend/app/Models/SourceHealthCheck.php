<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceHealthCheck extends Model
{
    protected $fillable = ['user_id', 'job_source_id', 'http_status', 'final_url', 'latency_ms',
        'sample_count', 'normalization_ok', 'duplicate_count', 'error'];

    protected function casts(): array
    {
        return ['normalization_ok' => 'boolean'];
    }
}
