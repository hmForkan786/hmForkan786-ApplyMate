<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\JobListing;
use App\Http\Resources\JobResource;
use App\Models\JobSearchPreference;
use App\Models\JobSource;
use App\Services\JobMatchingService;
use App\Services\JobSearchCriteriaService;
use Carbon\Carbon;
use Illuminate\Contracts\Pagination\LengthAwarePaginator;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Pagination\LengthAwarePaginator as Paginator;
use Illuminate\Support\Collection;
use Illuminate\Support\Str;
use Illuminate\Validation\Rule;
use Illuminate\Validation\ValidationException;

class JobController extends Controller
{
    public function __construct(
        private JobMatchingService $matcher,
        private JobSearchCriteriaService $criteriaService,
    ) {}

    public function index(Request $request): JsonResponse
    {
        $validated = $this->validateDiscovery($request, false);

        $query = JobListing::with('source');
        $usePreferences = $request->boolean('use_preferences');
        if ($usePreferences) {
            $this->criteriaService->applyPreferenceFilters($request->user(), $query);
            $preference = \App\Models\JobSearchPreference::where('user_id', $request->user()->id)->first();
            if ($preference && $preference->min_match_score) {
                $validated['min_match_score'] = max(
                    (int) ($validated['min_match_score'] ?? 0),
                    (int) $preference->min_match_score
                );
            }
        }
        $this->criteriaService->applyFilters($query, $validated, false);

        $sort = $validated['sort'] ?? 'relevance';
        $needsScores = $sort === 'match_score' || array_key_exists('min_match_score', $validated) || $usePreferences && isset($validated['min_match_score']);

        if ($needsScores) {
            $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
            $profile = $user->profile;
            $rows = $this->scoreJobs($query->get(), $user, $profile);

            if (array_key_exists('min_match_score', $validated)) {
                $min = (int) $validated['min_match_score'];
                $rows = $rows->filter(fn (array $row) => $row['match']['score'] >= $min)->values();
            }

            $rows = $this->sortJobRows($rows, $sort, $validated['q'] ?? null);

            // Jobs listing returns job records (not match wrappers) to preserve
            // the existing response shape; scores are used only for filtering/sorting.
            $jobsOnly = $rows->map(fn (array $row) => $row['job'])->values();
            $paginator = $this->paginateRows($jobsOnly, $validated['per_page'], $validated['page']);

            return response()->json($paginator);
        }

        $this->applyDbSort($query, $sort, $validated['q'] ?? null);
        $paginator = $query->paginate($validated['per_page'], ['*'], 'page', $validated['page']);

        return response()->json($paginator);
    }

    public function show(Request $request, JobListing $job): JsonResponse
    {
        $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $job->load('source');

        // Match score/skills and structured eligibility assessment are computed
        // deterministically for the signed-in user (no paid AI calls).
        $match = $this->matcher->score($job, $user, $user->profile);

        [$applyUrl, $applyUrlSafe] = $this->safeExternalApplyUrl($job->source_url);

        return response()->json([
            'job' => new JobResource($job),
            'match' => $match,
            'apply_url' => $applyUrl,
            'apply_url_safe' => $applyUrlSafe,
        ]);
    }

    /**
     * Read a job listing link and return the details found on the page so the
     * UI can pre-fill the add form. Fetching is SSRF-checked and read-only.
     */
    public function extractLink(Request $request, \App\Services\JobLinkExtractor $extractor): JsonResponse
    {
        $data = $request->validate([
            'url' => ['required', 'string', 'max:2048'],
        ]);

        $result = $extractor->extract((string) $data['url']);
        if (! ($result['ok'] ?? false)) {
            return response()->json([
                'message' => $result['message'] ?? 'Could not read the job link.',
                'reason' => $result['reason'] ?? 'fetch_failed',
            ], 422);
        }

        return response()->json($result);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'job_source_id' => ['nullable', 'integer', 'exists:job_sources,id'],
            'company_name' => ['required', 'string', 'max:255'],
            'company_website' => ['nullable', 'url', 'max:255'],
            'title' => ['required', 'string', 'max:255'],
            'location' => ['nullable', 'string', 'max:255'],
            'country' => ['nullable', 'string', 'max:80'],
            'remote_type' => ['nullable', Rule::in(['remote', 'on_site', 'hybrid'])],
            'employment_type' => ['nullable', 'string', 'max:80'],
            'salary_min' => ['nullable', 'integer', 'min:0'],
            'salary_max' => ['nullable', 'integer', 'min:0', 'gte:salary_min'],
            'salary_currency' => ['nullable', 'string', 'max:10'],
            'salary_period' => ['nullable', 'string', 'max:40'],
            'description' => ['required', 'string'],
            'requirements' => ['nullable', 'string'],
            'required_skills' => ['nullable', 'array'],
            'required_skills.*' => ['string', 'max:60'],
            'preferred_skills' => ['nullable', 'array'],
            'preferred_skills.*' => ['string', 'max:60'],
            'application_deadline' => ['nullable', 'date'],
            'source_url' => ['nullable', 'string', 'max:2048', function (string $attribute, mixed $value, \Closure $fail): void {
                if ($value === null || $value === '') {
                    return;
                }
                if (! $this->isSafeHttpUrl((string) $value)) {
                    $fail('The source URL must be a valid http or https URL.');
                }
            }],
            'external_id' => ['nullable', 'string', 'max:255'],
            'sponsorship_status' => ['nullable', Rule::in(['supported', 'unavailable', 'unknown'])],
            'posted_at' => ['nullable', 'date'],
        ]);

        // Deduplication: source + external_id, or normalized URL.
        $existing = null;
        if (! empty($data['job_source_id']) && ! empty($data['external_id'])) {
            $existing = JobListing::where('job_source_id', $data['job_source_id'])
                ->where('external_id', $data['external_id'])
                ->first();
        }
        if (! $existing && ! empty($data['source_url'])) {
            $hash = $this->urlHash($data['source_url']);
            $existing = JobListing::where('url_hash', $hash)->first();
            $data['url_hash'] = $hash;
        } else {
            $data['url_hash'] = ! empty($data['source_url']) ? $this->urlHash($data['source_url']) : null;
        }

        if ($existing) {
            return response()->json([
                'job' => $existing->load('source'),
                'duplicate' => true,
                'message' => 'Job already exists.',
            ], 200);
        }

        $job = JobListing::create($data);

        return response()->json(['job' => new JobResource($job->load('source'))], 201);
    }

    public function update(Request $request, JobListing $job): JsonResponse
    {
        $data = $request->validate([
            'job_source_id' => ['nullable', 'integer', 'exists:job_sources,id'],
            'company_name' => ['sometimes', 'required', 'string', 'max:255'],
            'company_website' => ['nullable', 'url', 'max:255'],
            'title' => ['sometimes', 'required', 'string', 'max:255'],
            'location' => ['nullable', 'string', 'max:255'],
            'country' => ['nullable', 'string', 'max:80'],
            'remote_type' => ['nullable', Rule::in(['remote', 'on_site', 'hybrid'])],
            'employment_type' => ['nullable', 'string', 'max:80'],
            'salary_min' => ['nullable', 'integer', 'min:0'],
            'salary_currency' => ['nullable', 'string', 'max:10'],
            'salary_period' => ['nullable', 'string', 'max:40'],
            'salary_max' => ['nullable', 'integer', 'min:0', 'gte:salary_min'],
            'description' => ['sometimes', 'required', 'string'],
            'requirements' => ['nullable', 'string'],
            'required_skills' => ['nullable', 'array'],
            'required_skills.*' => ['string', 'max:60'],
            'preferred_skills' => ['nullable', 'array'],
            'preferred_skills.*' => ['string', 'max:60'],
            'application_deadline' => ['nullable', 'date'],
            'source_url' => ['nullable', 'string', 'max:2048', function (string $attribute, mixed $value, \Closure $fail): void {
                if ($value === null || $value === '') {
                    return;
                }
                if (! $this->isSafeHttpUrl((string) $value)) {
                    $fail('The source URL must be a valid http or https URL.');
                }
            }],
            'external_id' => ['nullable', 'string', 'max:255'],
            'sponsorship_status' => ['nullable', Rule::in(['supported', 'unavailable', 'unknown'])],
            'posted_at' => ['nullable', 'date'],
        ]);

        if (array_key_exists('source_url', $data)) {
            $data['url_hash'] = $data['source_url'] ? $this->urlHash($data['source_url']) : null;
        }

        $job->update($data);

        return response()->json(['job' => new JobResource($job->fresh()->load('source'))]);
    }

    public function recommended(Request $request): JsonResponse
    {
        $validated = $this->validateDiscovery($request, true);

        $user = $request->user()->load(['profile', 'educations', 'experiences', 'resumes']);
        $profile = $user->profile;

        $query = JobListing::with('source');

        if (! ($validated['include_applied'] ?? false)) {
            $appliedIds = Application::where('user_id', $user->id)->pluck('job_listing_id')->all();
            if (! empty($appliedIds)) {
                $query->whereNotIn('id', $appliedIds);
            }
        }

        if ($request->boolean('use_preferences')) {
            $this->criteriaService->applyPreferenceFilters($request->user(), $query);
        }
        $this->criteriaService->applyFilters($query, $validated, true);

        $rows = $this->scoreJobs($query->get(), $user, $profile);

        $minScore = (int) ($validated['min_match_score'] ?? 0);
        if ($request->boolean('use_preferences')) {
            $pref = JobSearchPreference::where('user_id', $user->id)->first();
            if ($pref && $pref->min_match_score) {
                $minScore = max($minScore, (int) $pref->min_match_score);
            }
        }
        $minScore = max(0, min(100, $minScore));

        $rows = $rows->filter(fn (array $row) => $row['match']['score'] >= $minScore)->values();

        $sort = $validated['sort'] ?? 'match_score';
        $rows = $this->sortJobRows($rows, $sort, $validated['q'] ?? null);

        $paginator = $this->paginateRows($rows, $validated['per_page'], $validated['page']);

        return response()->json($paginator);
    }

    public function destroy(JobListing $job): JsonResponse
    {
        $job->delete();

        return response()->json(['message' => 'Job deleted.']);
    }

    // ---- Saved jobs (bookmarks) ----

    public function saved(Request $request): JsonResponse
    {
        $jobs = $request->user()
            ->savedJobs()
            ->with('jobListing.source')
            ->latest()
            ->get()
            ->pluck('jobListing')
            // Soft-deleted listings resolve to null and must never leak
            // into the saved-jobs response.
            ->filter()
            ->values();

        return response()->json(['jobs' => $jobs]);
    }

    public function save(Request $request, JobListing $job): JsonResponse
    {
        $request->user()->savedJobs()->firstOrCreate([
            'job_listing_id' => $job->id,
        ]);

        return response()->json(['saved' => true]);
    }

    public function unsave(Request $request, JobListing $job): JsonResponse
    {
        $request->user()->savedJobs()->where('job_listing_id', $job->id)->delete();

        return response()->json(['saved' => false]);
    }

    /**
     * Validate and normalize discovery/search parameters for Jobs and Recommended.
     * Backend validation is authoritative and rejects invalid ranges/values.
     *
     * @return array<string, mixed>
     */
    private function validateDiscovery(Request $request, bool $recommended): array
    {
        $validated = $request->validate([
            'q' => ['nullable', 'string', 'max:255'],
            'title' => ['nullable', 'string', 'max:255'],
            'company' => ['nullable', 'string', 'max:255'],
            'location' => ['nullable', 'string', 'max:255'],
            'country' => ['nullable', 'string', 'max:80'],
            'remote_type' => ['nullable', 'string', Rule::in(['remote', 'on_site', 'hybrid'])],
            'employment_type' => ['nullable', 'string', 'max:80'],
            'sponsorship_status' => ['nullable', 'string', Rule::in(['supported', 'unavailable', 'unknown'])],
            'job_source_id' => ['nullable', 'integer', 'exists:job_sources,id'],
            'salary_min' => ['nullable', 'integer', 'min:0'],
            'salary_max' => ['nullable', 'integer', 'min:0'],
            'min_match_score' => ['nullable', 'integer', 'min:0', 'max:100'],
            'published_within_days' => ['nullable', 'integer', 'min:1', 'max:3650'],
            'sort' => ['nullable', 'string', Rule::in(['relevance', 'newest', 'latest', 'posted', 'match_score', 'salary', 'salary_reliable', 'salary_desc', 'salary_asc', 'deadline'])],
            'page' => ['nullable', 'integer', 'min:1'],
            'per_page' => ['nullable', 'integer', 'min:1', 'max:50'],
            'use_preferences' => ['nullable', 'boolean'],
            'include_applied' => ['nullable', 'boolean'],
            // Explicit opt-in to include expired/past-deadline listings (active by default).
            'include_expired' => ['nullable', 'boolean'],
        ]);

        $salaryMin = array_key_exists('salary_min', $validated) ? (int) $validated['salary_min'] : null;
        $salaryMax = array_key_exists('salary_max', $validated) ? (int) $validated['salary_max'] : null;
        if ($salaryMin !== null && $salaryMax !== null && $salaryMin > $salaryMax) {
            throw ValidationException::withMessages([
                'salary_min' => ['The salary minimum must be less than or equal to the salary maximum.'],
            ]);
        }

        $validated['page'] = (int) ($validated['page'] ?? 1);
        $validated['per_page'] = (int) ($validated['per_page'] ?? 15);
        $validated['sort'] = $validated['sort'] ?? ($recommended ? 'match_score' : 'relevance');

        // Normalize empty strings to null so filters are not applied accidentally.
        foreach (['q', 'title', 'company', 'location', 'country', 'employment_type'] as $key) {
            if (isset($validated[$key]) && trim((string) $validated[$key]) === '') {
                unset($validated[$key]);
            }
        }

        return $validated;
    }

    /**
     * Filter building is delegated to JobSearchCriteriaService to keep discovery
     * and saved-search alert matching semantics identical (no duplication).
     */

    /**
     * @return Collection<int, array{job: JobListing, match: array<string,mixed>}> 
     */
    private function scoreJobs(Collection $jobs, $user, $profile): Collection
    {
        return $jobs->map(function (JobListing $job) use ($user, $profile) {
            return [
                'job' => $job,
                'match' => $this->matcher->score($job, $user, $profile),
            ];
        })->values();
    }

    /**
     * @param Collection<int, array{job: JobListing, match: array<string,mixed>}> $rows
     * @return Collection<int, array{job: JobListing, match: array<string,mixed>}> 
     */
    private function sortJobRows(Collection $rows, string $sort, ?string $query): Collection
    {
        return match ($sort) {
            'match_score' => $rows->sortByDesc(fn ($r) => [(int) ($r['match']['score'] ?? 0), $r['job']->id])->values(),
            'salary', 'salary_reliable', 'salary_desc' => $rows->sortByDesc(fn ($r) => $this->salarySortTuple($r['job']))->values(),
            'salary_asc' => $rows->sortBy(fn ($r) => $this->salaryAscTuple($r['job']))->values(),
            'relevance' => $rows->sortByDesc(fn ($r) => $this->relevanceTuple($r['job'], $query))->values(),
            default => $rows->sortByDesc(fn ($r) => $this->newestTuple($r['job']))->values(), // newest/latest/posted
        };
    }

    /**
     * Apply deterministic DB-side sorting with a stable secondary key.
     */
    private function applyDbSort(Builder $query, string $sort, ?string $search): void
    {
        if ($sort === 'relevance' && $search !== null && trim($search) !== '') {
            $q = $this->normalizeFreeText($search);
            $like = '%'.$q.'%';
            $title = $q.'%';
            // Deterministic relevance: title prefix > title contains > company/location contains > newest.
            $query->orderByRaw(
                'CASE '.
                'WHEN LOWER(title) LIKE ? THEN 4 '.
                'WHEN LOWER(title) LIKE ? THEN 3 '.
                'WHEN LOWER(company_name) LIKE ? THEN 2 '.
                'WHEN LOWER(COALESCE(location, "")) LIKE ? OR LOWER(COALESCE(country, "")) LIKE ? THEN 1 '.
                'ELSE 0 END DESC',
                [$title, $like, $like, $like, $like]
            )->orderByDesc('posted_at')->orderByDesc('id');

            return;
        }

        match ($sort) {
            'salary', 'salary_reliable' => $query
                ->orderByRaw('CASE WHEN salary_max IS NULL AND salary_min IS NULL THEN 1 ELSE 0 END')
                ->orderByRaw('COALESCE(salary_max, salary_min, 0) DESC')
                ->orderByDesc('posted_at')->orderByDesc('id'),
            'salary_desc' => $query->orderByDesc('salary_max')->orderByDesc('id'),
            'salary_asc' => $query->orderBy('salary_min')->orderByDesc('id'),
            'deadline' => $query->orderBy('application_deadline')->orderByDesc('id'),
            default => $query->orderByDesc('posted_at')->orderByDesc('id'), // newest/latest/posted/relevance(no query)
        };
    }

    /**
     * Reliable salary ordering: jobs with any known salary value rank before
     * unknown salary jobs; never fabricate values.
     *
     * @return array{int,int,int,int}
     */
    private function salarySortTuple(JobListing $job): array
    {
        $hasSalary = $job->salary_min !== null || $job->salary_max !== null;
        $value = (int) ($job->salary_max ?? $job->salary_min ?? 0);
        $posted = $job->posted_at ? $job->posted_at->getTimestamp() : 0;

        return [$hasSalary ? 1 : 0, $value, $posted, (int) $job->id];
    }

    /**
     * @return array{int,int,int,int}
     */
    private function salaryAscTuple(JobListing $job): array
    {
        $hasSalary = $job->salary_min !== null || $job->salary_max !== null;
        $value = (int) ($job->salary_min ?? $job->salary_max ?? PHP_INT_MAX);

        return [$hasSalary ? 0 : 1, $value, - (int) $job->id, 0];
    }

    /**
     * @return array{int,int,int}
     */
    private function newestTuple(JobListing $job): array
    {
        $posted = $job->posted_at ? $job->posted_at->getTimestamp() : 0;

        return [$posted, (int) $job->id, 0];
    }

    /**
     * Deterministic relevance for in-memory (scored) result sets.
     *
     * @return array{int,int,int,int}
     */
    private function relevanceTuple(JobListing $job, ?string $query): array
    {
        $posted = $job->posted_at ? $job->posted_at->getTimestamp() : 0;
        if ($query === null || trim($query) === '') {
            return [0, $posted, (int) $job->id, 0];
        }

        $q = $this->normalizeFreeText($query);
        $title = $this->normalizeFreeText((string) $job->title);
        $company = $this->normalizeFreeText((string) $job->company_name);
        $location = $this->normalizeFreeText((string) ($job->location ?? '').' '.($job->country ?? ''));
        $description = $this->normalizeFreeText((string) ($job->description ?? ''));

        $rank = 0;
        if ($q !== '' && str_starts_with($title, $q)) {
            $rank = 4;
        } elseif ($q !== '' && str_contains($title, $q)) {
            $rank = 3;
        } elseif ($q !== '' && (str_contains($company, $q) || str_contains($location, $q))) {
            $rank = 2;
        } elseif ($q !== '' && str_contains($description, $q)) {
            $rank = 1;
        }

        return [$rank, $posted, (int) $job->id, 0];
    }

    /**
     * Normalize free text for deterministic comparisons: lowercase and collapse
     * whitespace (no unsafe fuzzy matching).
     */
    private function normalizeFreeText(string $value): string
    {
        return $this->criteriaService->normalizeFreeText($value);
    }

    /**
     * Paginate an in-memory collection after authoritative filtering.
     *
     * @param Collection<int, mixed> $rows
     * @return array<string, mixed>
     */
    private function paginateRows(Collection $rows, int $perPage, int $page): array
    {
        $total = $rows->count();
        $lastPage = max(1, (int) ceil($total / $perPage));
        $page = min($page, $lastPage);
        $items = $rows->slice(($page - 1) * $perPage, $perPage)->values();

        return [
            'data' => $items,
            'current_page' => $page,
            'last_page' => $lastPage,
            'per_page' => $perPage,
            'total' => $total,
            'from' => $total === 0 ? null : (($page - 1) * $perPage) + 1,
            'to' => $total === 0 ? null : min($page * $perPage, $total),
        ];
    }

    private function urlHash(string $url): string
    {
        $normalized = strtolower(trim($url));
        $normalized = preg_replace('#\?.*$#', '', $normalized);
        $normalized = rtrim($normalized, '/');

        return hash('sha256', $normalized);
    }

    /**
     * Validate an external apply/source URL for safe outbound linking.
     * Only absolute http/https URLs are allowed; unsafe schemes (javascript,
     * data, file, etc.) and malformed URLs are rejected. No bypassing of
     * Cloudflare/CAPTCHA/auth/anti-bot controls is performed.
     */
    private function isSafeHttpUrl(string $url): bool
    {
        $url = trim($url);
        if ($url === '' || strlen($url) > 2048) {
            return false;
        }

        $parts = parse_url($url);
        if ($parts === false || ! is_array($parts)) {
            return false;
        }

        $scheme = strtolower((string) ($parts['scheme'] ?? ''));
        $host = (string) ($parts['host'] ?? '');

        if (! in_array($scheme, ['http', 'https'], true)) {
            return false;
        }

        if ($host === '' || preg_match('/\s/', $url)) {
            return false;
        }

        return filter_var($url, FILTER_VALIDATE_URL) !== false;
    }

    /**
     * @return array{0: ?string, 1: bool} [safe_apply_url, is_safe]
     */
    private function safeExternalApplyUrl(?string $sourceUrl): array
    {
        if ($sourceUrl === null || trim($sourceUrl) === '') {
            return [null, false];
        }

        $url = trim($sourceUrl);
        $safe = $this->isSafeHttpUrl($url);

        // Preserve original source URL/provenance in the job record; only expose
        // a sanitized apply URL when it is safe to follow.
        return [$safe ? $url : null, $safe];
    }
}
