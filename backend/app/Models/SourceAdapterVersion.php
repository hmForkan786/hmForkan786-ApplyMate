<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceAdapterVersion extends Model
{
    protected $fillable = ['user_id', 'source_integration_id', 'version', 'spec', 'approved', 'enabled', 'fixture_result'];

    protected function casts(): array
    {
        return ['spec' => 'array', 'fixture_result' => 'array', 'approved' => 'boolean', 'enabled' => 'boolean'];
    }
}
