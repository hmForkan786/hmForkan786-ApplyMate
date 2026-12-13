<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceImportRow extends Model
{
    protected $fillable = ['user_id', 'job_import_id', 'row_number', 'status', 'reason', 'raw', 'normalized'];

    protected function casts(): array
    {
        return ['raw' => 'array', 'normalized' => 'array'];
    }
}
