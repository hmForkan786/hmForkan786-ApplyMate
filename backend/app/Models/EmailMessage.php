<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

/**
 * Gmail message metadata with explainable classification.
 * Never contains full message bodies by design.
 */
class EmailMessage extends Model
{
    public const CATEGORIES = [
        'INTERVIEW_INVITATION',
        'REJECTION',
        'JOB_OFFER',
        'ASSESSMENT',
        'FOLLOW_UP_REQUEST',
        'APPLICATION_CONFIRMATION',
        'OTHER',
        'UNKNOWN',
    ];

    protected $fillable = [
        'user_id',
        'email_account_connection_id',
        'application_id',
        'gmail_message_id',
        'thread_id',
        'subject',
        'sender_email',
        'sender_name',
        'snippet',
        'received_at',
        'category',
        'confidence',
        'explanation',
        'classification_source',
        'user_corrected',
        'user_category',
        'classified_at',
        'metadata',
    ];

    protected function casts(): array
    {
        return [
            'received_at' => 'datetime',
            'classified_at' => 'datetime',
            'user_corrected' => 'boolean',
            'confidence' => 'float',
            'metadata' => 'array',
        ];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function connection(): BelongsTo
    {
        return $this->belongsTo(EmailAccountConnection::class, 'email_account_connection_id');
    }

    public function application(): BelongsTo
    {
        return $this->belongsTo(Application::class);
    }

    /** Effective category: a user correction always wins. */
    public function effectiveCategory(): string
    {
        return $this->user_corrected && $this->user_category
            ? $this->user_category
            : $this->category;
    }
}
