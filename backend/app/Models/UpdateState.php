<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class UpdateState extends Model
{
    protected $fillable = [
        'state',
        'from_version',
        'to_version',
        'package_path',
        'package_sha256',
        'metadata',
        'error_message',
        'started_at',
        'completed_at',
    ];

    protected $casts = [
        'metadata' => 'array',
        'started_at' => 'datetime',
        'completed_at' => 'datetime',
    ];
}
