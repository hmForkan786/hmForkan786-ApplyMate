<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceSyncRun extends Model
{
    protected $fillable = ['user_id', 'job_source_id', 'status', 'items_fetched', 'items_created',
        'items_deduped', 'duration_ms', 'error_summary'];
}
