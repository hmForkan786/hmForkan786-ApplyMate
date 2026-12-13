<?php

namespace App\Services;

use App\Models\JobListing;
use App\Models\JobSearchPreference;
use Carbon\Carbon;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Http\Request;
use Illuminate\Support\Arr;
use Illuminate\Validation\Rule;
use Illuminate\Validation\ValidationException;

/**
 * Centralizes job discovery filter validation and query building so the Jobs
 * API and saved-search/alert matching share identical, deterministic semantics.
 *
 * No paid AI calls are used for ordinary search or alert matching.
 */
class JobSearchCriteriaService
{
    /** Supported, storable criteria keys (filters/sort only). */
    public const CRITERIA_KEYS = [
        'q', 'title', 'company', 'location', 'country', 'remote_type',
        'employment_type', 'sponsorship_status', 'job_source_id',
        'salary_min', 'salary_max', 'min_match_score', 'published_within_days',
        'sort', 'use_preferences', 'include_expired',
    ];

    /**
     * Validation rules for persisted/posted criteria arrays (no pagination).
     *
     * @return array<string, mixed>
     */
    public function criteriaRules(bool $sometimes = false): array
    {
        $prefix = $sometimes ? 'sometimes|' : 'nullable|';

        return [
            'q' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:255'],
            'title' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:255'],
            'company' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:255'],
            'location' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:255'],
            'country' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:80'],
            'remote_type' => [$sometimes ? 'sometimes' : 'nullable', 'string', Rule::in(['remote', 'on_site', 'hybrid'])],
            'employment_type' => [$sometimes ? 'sometimes' : 'nullable', 'string', 'max:80'],
            'sponsorship_status' => [$sometimes ? 'sometimes' : 'nullable', 'string', Rule::in(['supported', 'unavailable', 'unknown'])],
            'job_source_id' => [$sometimes ? 'sometimes' : 'nullable', 'integer', 'exists:job_sources,id'],
            'salary_min' => [$sometimes ? 'sometimes' : 'nullable', 'integer', 'min:0'],
            'salary_max' => [$sometimes ? 'sometimes' : 'nullable', 'integer', 'min:0'],
            'min_match_score' => [$sometimes ? 'sometimes' : 'nullable', 'integer', 'min:0', 'max:100'],
            'published_within_days' => [$sometimes ? 'sometimes' : 'nullable', 'integer', 'min:1', 'max:3650'],
            'sort' => [$sometimes ? 'sometimes' : 'nullable', 'string', Rule::in(['relevance', 'newest', 'latest', 'posted', 'match_score', 'salary', 'salary_reliable', 'salary_desc', 'salary_asc', 'deadline'])],
            'use_preferences' => [$sometimes ? 'sometimes' : 'nullable', 'boolean'],
            // Explicit opt-in to include expired/past-deadline listings (excluded by default).
            'include_expired' => [$sometimes ? 'sometimes' : 'nullable', 'boolean'],
        ];
    }

    /**
     * Normalize and validate a criteria array, enforcing cross-field rules.
     *
     * @param array<string,mixed> $criteria
     * @return array<string,mixed>
     */
    public function normalizeCriteria(array $criteria): array
    {
        $criteria = Arr::only($criteria, self::CRITERIA_KEYS);

        $salaryMin = array_key_exists('salary_min', $criteria) && $criteria['salary_min'] !== null ? (int) $criteria['salary_min'] : null;
        $salaryMax = array_key_exists('salary_max', $criteria) && $criteria['salary_max'] !== null ? (int) $criteria['salary_max'] : null;
        if ($salaryMin !== null && $salaryMax !== null && $salaryMin > $salaryMax) {
            throw ValidationException::withMessages([
                'criteria.salary_min' => ['The salary minimum must be less than or equal to the salary maximum.'],
            ]);
        }

        foreach (['q', 'title', 'company', 'location', 'country', 'employment_type'] as $key) {
            if (array_key_exists($key, $criteria) && is_string($criteria[$key]) && trim($criteria[$key]) === '') {
                unset($criteria[$key]);
            }
        }

        // Drop null/empty-option values so stored criteria stays clean.
        foreach ($criteria as $k => $v) {
            if ($v === null || $v === '') {
                unset($criteria[$k]);
            }
        }

        return $criteria;
    }

    /**
     * Apply saved user preference constraints (same semantics as Jobs API).
     */
    public function applyPreferenceFilters($user, Builder $query): void
    {
        $pref = JobSearchPreference::where('user_id', $user->id)->first();
        if (! $pref) {
            return;
        }

        if (! empty($pref->countries)) {
            $query->whereIn('country', $pref->countries);
        }
        if (! empty($pref->remote_types)) {
            $query->whereIn('remote_type', $pref->remote_types);
        }
        if (! empty($pref->employment_types)) {
            $query->whereIn('employment_type', $pref->employment_types);
        }

        // Titles and keywords are matched against the searchable job text. A
        // preference with no matching field is ignored, preserving normal search.
        if (! empty($pref->titles)) {
            $query->where(function ($q) use ($pref) {
                foreach ($pref->titles as $title) {
                    $like = '%'.$this->normalizeFreeText((string) $title).'%';
                    $q->orWhereRaw('LOWER(title) like ?', [$like]);
                }
            });
        }
        if (! empty($pref->keywords)) {
            $query->where(function ($q) use ($pref) {
                foreach ($pref->keywords as $keyword) {
                    $like = '%'.$this->normalizeFreeText((string) $keyword).'%';
                    $q->orWhereRaw('LOWER(title) like ?', [$like])
                        ->orWhereRaw('LOWER(company_name) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(description, "")) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(requirements, "")) like ?', [$like]);
                }
            });
        }
        if (! empty($pref->industries)) {
            $query->where(function ($q) use ($pref) {
                foreach ($pref->industries as $industry) {
                    $like = '%'.$this->normalizeFreeText((string) $industry).'%';
                    $q->orWhereRaw('LOWER(title) like ?', [$like])
                        ->orWhereRaw('LOWER(company_name) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(description, "")) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(requirements, "")) like ?', [$like]);
                }
            });
        }
        if (is_string($pref->experience_level) && trim($pref->experience_level) !== '') {
            $term = $this->normalizeFreeText($pref->experience_level);
            $query->where(function ($q) use ($term) {
                $q->whereRaw('LOWER(COALESCE(title, "")) like ?', ['%'.$term.'%'])
                    ->orWhereRaw('LOWER(COALESCE(description, "")) like ?', ['%'.$term.'%'])
                    ->orWhereRaw('LOWER(COALESCE(requirements, "")) like ?', ['%'.$term.'%'])
                    ->orWhereRaw('LOWER(COALESCE(employment_type, "")) like ?', ['%'.$term.'%']);
            });
        }

        // Salary preference is strict: an unknown salary or a different currency
        // cannot satisfy it.
        if ($pref->min_salary) {
            $query->whereNotNull('salary_max')
                ->where('salary_max', '>=', $pref->min_salary);
            if (is_string($pref->salary_currency) && trim($pref->salary_currency) !== '') {
                $query->where('salary_currency', strtoupper(trim($pref->salary_currency)));
            }
        }
        if ($pref->sponsorship_preference === 'supported') {
            $query->where('sponsorship_status', 'supported');
        }
    }

    /**
     * Apply authoritative discovery filters to a jobs query.
     *
     * @param array<string,mixed> $filters
     */
    public function applyFilters(Builder $query, array $filters, bool $forRecommended = false): void
    {
        if (isset($filters['q'])) {
            $q = $this->normalizeFreeText((string) $filters['q']);
            $like = '%'.$q.'%';
            $query->where(function (Builder $sub) use ($like, $forRecommended) {
                $sub->whereRaw('LOWER(title) like ?', [$like])
                    ->orWhereRaw('LOWER(company_name) like ?', [$like]);
                if (! $forRecommended) {
                    $sub->orWhereRaw('LOWER(COALESCE(description, "")) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(location, "")) like ?', [$like])
                        ->orWhereRaw('LOWER(COALESCE(country, "")) like ?', [$like]);
                }
            });
        }

        if (isset($filters['title'])) {
            $like = '%'.$this->normalizeFreeText((string) $filters['title']).'%';
            $query->whereRaw('LOWER(title) like ?', [$like]);
        }

        if (isset($filters['company'])) {
            $like = '%'.$this->normalizeFreeText((string) $filters['company']).'%';
            $query->whereRaw('LOWER(company_name) like ?', [$like]);
        }

        if (isset($filters['location'])) {
            $like = '%'.$this->normalizeFreeText((string) $filters['location']).'%';
            $query->where(function (Builder $sub) use ($like) {
                $sub->whereRaw('LOWER(COALESCE(location, "")) like ?', [$like])
                    ->orWhereRaw('LOWER(COALESCE(country, "")) like ?', [$like]);
            });
        }

        if (isset($filters['country'])) {
            $query->where('country', $filters['country']);
        }

        if (isset($filters['remote_type'])) {
            $query->where('remote_type', $filters['remote_type']);
        }

        if (isset($filters['employment_type'])) {
            $like = '%'.$this->normalizeFreeText((string) $filters['employment_type']).'%';
            $query->whereRaw('LOWER(COALESCE(employment_type, "")) like ?', [$like]);
        }

        if (isset($filters['sponsorship_status'])) {
            $query->where('sponsorship_status', $filters['sponsorship_status']);
        }

        if (isset($filters['job_source_id'])) {
            $query->where('job_source_id', (int) $filters['job_source_id']);
        }

        if (array_key_exists('salary_min', $filters)) {
            $min = (int) $filters['salary_min'];
            $query->where(function (Builder $q) use ($min) {
                $q->whereNull('salary_max')->orWhere('salary_max', '>=', $min);
            });
        }

        if (array_key_exists('salary_max', $filters)) {
            $max = (int) $filters['salary_max'];
            $query->where(function (Builder $q) use ($max) {
                $q->whereNull('salary_min')->orWhere('salary_min', '<=', $max);
            });
        }

        if (isset($filters['published_within_days'])) {
            $days = (int) $filters['published_within_days'];
            $cutoff = Carbon::now()->subDays($days);
            $query->whereNotNull('posted_at')->where('posted_at', '>=', $cutoff);
        }

        // Lifecycle: exclude expired and past-deadline listings from active
        // discovery/recommendations/alerts by default. Explicit opt-in includes them.
        // Records are never deleted; classification is derived from dates only.
        $includeExpired = filter_var($filters['include_expired'] ?? false, FILTER_VALIDATE_BOOLEAN);
        if (! $includeExpired) {
            $today = Carbon::now()->toDateString();
            $query->where(function (Builder $active) use ($today) {
                $active->where(function (Builder $notExpired) use ($today) {
                    $notExpired->whereNull('expires_at')->orWhereDate('expires_at', '>=', $today);
                })->where(function (Builder $notPastDeadline) use ($today) {
                    $notPastDeadline->whereNull('application_deadline')->orWhereDate('application_deadline', '>=', $today);
                });
            });
        }
    }

    public function normalizeFreeText(string $value): string
    {
        $normalized = mb_strtolower(trim($value));

        return preg_replace('/\s+/', ' ', $normalized) ?? $normalized;
    }
}
