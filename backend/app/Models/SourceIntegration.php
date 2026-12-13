<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceIntegration extends Model
{
    protected $fillable = ['user_id', 'job_source_id', 'integration_method', 'config', 'encrypted_credentials', 'status'];

    protected function casts(): array
    {
        return ['config' => 'array', 'encrypted_credentials' => 'encrypted:array'];
    }
}
