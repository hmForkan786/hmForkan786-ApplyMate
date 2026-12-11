<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\SoftDeletes;

class JobListing extends Model
{
    use HasFactory, SoftDeletes;

    protected static function booted(): void
    {
        static::saving(function (self $job) {
            $company = static::normalizeForHash($job->company_name);
            $title = static::normalizeForHash($job->title);
            $location = static::normalizeForHash($job->location);
            $job->dedup_hash = static::dedupHashFor($job->company_name, $job->title, $job->location);

            // Keep quality indicators in sync for records created manually as well
            // as records created through the import pipeline.
            $issues = [];
            if ($title === '') $issues[] = 'missing_title';
            if ($company === '') $issues[] = 'missing_company';
            if (trim((string) $job->description) === '') $issues[] = 'missing_description';
            if ($location === '' && empty($job->country)) $issues[] = 'missing_location';
            if (empty($job->employment_type)) $issues[] = 'missing_employment_type';
            $job->data_quality = empty($issues) ? 'complete' : (count($issues) <= 2 ? 'partial' : 'incomplete');
            $job->quality_issues = $issues ?: null;
        });
    }

    /**
     * Normalize free-text fields before hashing so whitespace/case variants of
     * the same company, title and location resolve to the same duplicate key.
     */
    public static function dedupHashFor(?string $company, ?string $title, ?string $location): string
    {
        return hash('sha256', implode('|', [
            static::normalizeForHash($company),
            static::normalizeForHash($title),
            static::normalizeForHash($location),
        ]));
    }

    public static function normalizeForHash(?string $value): string
    {
        return strtolower(preg_replace('/\s+/', ' ', trim((string) $value)) ?? '');
    }

    protected $fillable = [
        'job_source_id',
        'company_name',
        'company_website',
        'title',
        'location',
        'country',
        'remote_type',
        'employment_type',
        'salary_min',
        'salary_max',
        'salary_currency',
        'salary_period',
        'description',
        'requirements',
        'required_skills',
        'preferred_skills',
        'dedup_hash',
        'content_hash',
        'duplicate_of_id',
        'dedup_score',
        'duplicate_status',
        'data_quality',
        'quality_issues',
        'sponsorship_evidence',
        'expires_at',
        'application_deadline',
        'source_url',
        'url_hash',
        'external_id',
        'sponsorship_status',
        'posted_at',
    ];

    /**
     * Expose derived lifecycle/freshness consistently in API responses.
     * Values are computed from existing dates/timestamps only (never fabricated).
     */
    protected $appends = [
        'lifecycle_status',
        'lifecycle_label',
        'is_active_listing',
        'freshness',
    ];

    protected function casts(): array
    {
        return [
            'application_deadline' => 'date',
            'expires_at' => 'date',
            'posted_at' => 'datetime',
            'salary_min' => 'integer',
            'salary_max' => 'integer',
            'required_skills' => 'array',
            'preferred_skills' => 'array',
            'quality_issues' => 'array',
        ];
    }

    /**
     * Classify listing lifecycle deterministically from existing dates.
     * - expired: expires_at is past.
     * - past_deadline: not expired but application_deadline is past.
     * - active: has a known future/current expiry or deadline indicating openness.
     * - unknown_expiry: no expiry/deadline evidence available.
     *
     * A failed source import never changes this classification.
     */
    public function lifecycleStatus(): string
    {
        $today = now()->startOfDay();

        if ($this->expires_at && $this->expires_at->lt($today)) {
            return 'expired';
        }

        if ($this->application_deadline && $this->application_deadline->lt($today)) {
            return 'past_deadline';
        }

        if ($this->expires_at || $this->application_deadline) {
            return 'active';
        }

        return 'unknown_expiry';
    }

    public function getLifecycleStatusAttribute(): string
    {
        return $this->lifecycleStatus();
    }

    public function getLifecycleLabelAttribute(): string
    {
        return match ($this->lifecycleStatus()) {
            'expired' => 'Expired',
            'past_deadline' => 'Past application deadline',
            'active' => 'Active',
            default => 'Missing/unknown expiry',
        };
    }

    public function getIsActiveListingAttribute(): bool
    {
        $status = $this->lifecycleStatus();
        // "Active results" exclude expired and past-deadline; unknown expiry remains visible.
        return ! in_array($status, ['expired', 'past_deadline'], true);
    }

    /**
     * Freshness indicators derived from actual source/import/listing timestamps.
     * Never fabricate verification dates.
     *
     * @return array<string,mixed>
     */
    public function getFreshnessAttribute(): array
    {
        $source = $this->relationLoaded('source') ? $this->source : null;

        return [
            'posted_at' => $this->posted_at?->toISOString(),
            'last_seen_at' => $this->updated_at?->toISOString(),
            'source_last_success_at' => $source?->last_success_at?->toISOString(),
            'source_last_imported_at' => $source?->last_imported_at?->toISOString(),
        ];
    }

    public function source(): BelongsTo
    {
        return $this->belongsTo(JobSource::class, 'job_source_id');
    }

    public function savedBy(): HasMany
    {
        return $this->hasMany(SavedJob::class);
    }
}
