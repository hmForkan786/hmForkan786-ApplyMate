<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class BackupRecord extends Model
{
    protected $fillable = [
        'backup_id',
        'status',
        'format_version',
        'application_version',
        'archive_path',
        'size_bytes',
        'database_driver',
        'manifest',
        'included_files',
        'verified_at',
    ];

    protected $casts = [
        'manifest' => 'array',
        'included_files' => 'array',
        'verified_at' => 'datetime',
    ];
}
