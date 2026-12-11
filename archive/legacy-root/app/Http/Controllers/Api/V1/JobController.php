<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\JobListing;
use App\Models\JobSource;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Str;
use Illuminate\Validation\Rule;

class JobController extends Controller
{
    public function __construct(private \App\Services\JobMatchingService $matcher) {}

    public function index(Request $request): JsonResponse
    {
        $query = JobListing::with('source');

        if ($search = $request->string('q')->toString()) {
            $query->where(function ($q) use ($search) {
                $q->where('title', 'like', "%{$search}%")
                    ->orWhere('company_name', 'like', "%{$search}%")
                    ->orWhere('description', 'like', "%{$search}%")
                    ->orWhere('location', 'like', "%{$search}%");
            });
        }

        if ($title = $request->string('title')->toString()) {
            $query->where('title', 'like', "%{$title}%");
        }

        if ($location = $request->string('location')->toString()) {
            $query->where(function ($q) use ($location) {
                $q->where('location', 'like', "%{$location}%")
                    ->orWhere('country', 'like', "%{$location}%");
            });
        }

        if ($remote = $request->string('remote_type')->toString()) {
            $query->where('remote_type', $remote);
        }

        if ($employment = $request->string('employment_type')->toString()) {
            $query->where('employment_type', $employment);
        }

        if ($sponsorship = $request->string('sponsorship_status')->toString()) {
            $query->where('sponsorship_status', $sponsorship);
        }

        if ($request->filled('salary_min')) {
            $query->where(function ($q) use ($request) {
                $q->whereNull('salary_max')
                    ->orWhere('salary_max', '>=', (int) $request->input('salary_min'));
            });
        }

        if ($request->filled('salary_max')) {
            $query->where(function ($q) use ($request) {
                $q->whereNull('salary_min')
                    ->orWhere('salary_min', '<=', (int) $request->input('salary_max'));
            });
        }

        $sort = $request->string('sort')->toString() ?: 'latest';
        match ($sort) {
            'salary_desc' => $query->orderByDesc('salary_max')->orderByDesc('id'),
            'salary_asc' => $query->orderBy('salary_min')->orderByDesc('id'),
            'deadline' => $query->orderBy('application_deadline')->orderByDesc('id'),
            default => $query->orderByDesc('posted_at')->orderByDesc('id'),
        };

        $perPage = min((int) ($request->input('per_page', 15)), 50);
        $paginator = $query->paginate($perPage);

        return response()->json($paginator);
    }

    public function show(JobListing $job): JsonResponse
    {
        return response()->json(['job' => $job->load('source')]);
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
            'application_deadline' => ['nullable', 'date'],
            'source_url' => ['nullable', 'url', 'max:2048'],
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

        return response()->json(['job' => $job->load('source')], 201);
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
            'salary_max' => ['nullable', 'integer', 'min:0'],
            'salary_currency' => ['nullable', 'string', 'max:10'],
            'salary_period' => ['nullable', 'string', 'max:40'],
            'description' => ['sometimes', 'required', 'string'],
            'requirements' => ['nullable', 'string'],
            'application_deadline' => ['nullable', 'date'],
            'source_url' => ['nullable', 'url', 'max:2048'],
            'external_id' => ['nullable', 'string', 'max:255'],
            'sponsorship_status' => ['nullable', Rule::in(['supported', 'unavailable', 'unknown'])],
            'posted_at' => ['nullable', 'date'],
        ]);

        if (array_key_exists('source_url', $data)) {
            $data['url_hash'] = $data['source_url'] ? $this->urlHash($data['source_url']) : null;
        }

        $job->update($data);

        return response()->json(['job' => $job->fresh()->load('source')]);
    }

    public function recommended(Request $request): JsonResponse
    {
        $user = $request->user()->load(['profile', 'educations', 'experiences', 'resumes']);
        $profile = $user->profile;

        $appliedIds = [];
        if (! $request->boolean('include_applied')) {
            $appliedIds = \App\Models\Application::where('user_id', $user->id)->pluck('job_listing_id')->all();
        }

        $query = JobListing::with('source');
        if (! empty($appliedIds)) {
            $query->whereNotIn('id', $appliedIds);
        }

        if ($search = $request->string('q')->toString()) {
            $query->where(function ($q) use ($search) {
                $q->where('title', 'like', "%{$search}%")
                    ->orWhere('company_name', 'like', "%{$search}%");
            });
        }
        if ($remote = $request->string('remote_type')->toString()) {
            $query->where('remote_type', $remote);
        }
        if ($sponsorship = $request->string('sponsorship_status')->toString()) {
            $query->where('sponsorship_status', $sponsorship);
        }

        $perPage = min((int) ($request->input('per_page', 15)), 50);
        $jobs = $query->get();

        $scored = $jobs->map(function (JobListing $job) use ($user, $profile) {
            $match = $this->matcher->score($job, $user, $profile);

            return [
                'job' => $job,
                'match' => $match,
            ];
        })->sortByDesc(fn ($row) => $row['match']['score'])->values();

        // Manual pagination
        $page = max(1, (int) $request->input('page', 1));
        $total = $scored->count();
        $slice = $scored->slice(($page - 1) * $perPage, $perPage)->values();

        return response()->json([
            'data' => $slice,
            'current_page' => $page,
            'last_page' => (int) ceil($total / $perPage) ?: 1,
            'per_page' => $perPage,
            'total' => $total,
        ]);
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
            ->pluck('jobListing');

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

    private function urlHash(string $url): string
    {
        $normalized = strtolower(trim($url));
        $normalized = preg_replace('#\?.*$#', '', $normalized);
        $normalized = rtrim($normalized, '/');

        return hash('sha256', $normalized);
    }
}
