<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\SoftDeletes;

class Application extends Model
{
    use HasFactory, SoftDeletes;

    public const STATUSES = [
        'draft', 'saved', 'ready', 'applied', 'assessment',
        'interview', 'offer', 'rejected', 'withdrawn',
    ];

    protected $fillable = [
        'user_id',
        'job_listing_id',
        'resume_id',
        'status',
        'applied_date',
        'follow_up_date',
        'interview_date',
        'reminder_at',
        'interview_notes',
        'cover_letter',
        'notes',
        'source',
        'external_application_url',
    ];

    protected function casts(): array
    {
        return [
            'applied_date' => 'date:Y-m-d',
            'follow_up_date' => 'date:Y-m-d',
            'interview_date' => 'datetime',
            'reminder_at' => 'datetime',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function jobListing(): BelongsTo
    {
        return $this->belongsTo(JobListing::class);
    }

    public function resume(): BelongsTo
    {
        return $this->belongsTo(Resume::class);
    }

    public function statusHistories(): HasMany
    {
        return $this->hasMany(ApplicationStatusHistory::class)->orderByDesc('created_at')->orderByDesc('id');
    }
}
