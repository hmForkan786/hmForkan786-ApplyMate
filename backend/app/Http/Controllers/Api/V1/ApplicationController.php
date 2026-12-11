<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\ApplicationStatusHistory;
use App\Models\JobListing;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Validation\Rule;

class ApplicationController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        $query = $request->user()->applications()->with(['jobListing.source', 'resume']);

        if ($status = $request->string('status')->toString()) {
            $query->where('status', $status);
        }

        if ($search = $request->string('q')->toString()) {
            $query->whereHas('jobListing', function ($q) use ($search) {
                $q->where('title', 'like', "%{$search}%")
                    ->orWhere('company_name', 'like', "%{$search}%");
            });
        }

        $sort = $request->string('sort')->toString() ?: 'latest';
        match ($sort) {
            'applied' => $query->orderByDesc('applied_date')->orderByDesc('id'),
            'status' => $query->orderBy('status')->orderByDesc('id'),
            default => $query->orderByDesc('created_at'),
        };

        $perPage = min((int) ($request->input('per_page', 15)), 50);

        return response()->json($query->paginate($perPage));
    }

    public function show(Application $application): JsonResponse
    {
        $this->authorizeOwnership(request(), $application->user_id);

        return response()->json([
            'application' => $application->load(['jobListing.source', 'resume', 'statusHistories']),
        ]);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'job_listing_id' => ['required', 'integer', Rule::exists('job_listings', 'id')->whereNull('deleted_at')],
            'resume_id' => ['nullable', 'integer', 'exists:resumes,id'],
            'status' => ['nullable', Rule::in(Application::STATUSES)],
            'applied_date' => ['nullable', 'date'],
            'interview_date' => ['nullable', 'date'],
            'cover_letter' => ['nullable', 'string'],
            'notes' => ['nullable', 'string'],
            'source' => ['nullable', 'string', 'max:80'],
            'external_application_url' => ['nullable', 'url', 'max:2048'],
        ]);

        $user = $request->user();

        // Prevent duplicate application for the same user/job. A
        // soft-deleted application still occupies the unique
        // (user_id, job_listing_id) key, so it is looked up withTrashed
        // and restored below instead of violating the constraint.
        $existing = Application::withTrashed()
            ->where('user_id', $user->id)
            ->where('job_listing_id', $data['job_listing_id'])
            ->first();

        if ($existing && ! $existing->trashed()) {
            return response()->json([
                'message' => 'An application for this job already exists.',
                'application' => $existing->load(['jobListing.source', 'resume']),
            ], 409);
        }

        // Ensure resume belongs to user.
        if (! empty($data['resume_id'])) {
            $resume = \App\Models\Resume::find($data['resume_id']);
            if (! $resume || $resume->user_id !== $user->id) {
                return response()->json([
                    'message' => 'Invalid resume.',
                    'errors' => ['resume_id' => ['Resume does not belong to you.']],
                ], 422);
            }
        }

        $data['user_id'] = $user->id;
        $data['status'] = $data['status'] ?? 'draft';

        if ($existing) {
            // Re-applying after deletion: restore the trashed row as a
            // fresh application cycle instead of inserting a duplicate.
            $previousStatus = $existing->status;
            $existing->restore();
            $existing->fill($data);
            $existing->save();

            ApplicationStatusHistory::create([
                'application_id' => $existing->id,
                'from_status' => $previousStatus,
                'to_status' => $existing->status,
                'notes' => 'Application recreated after deletion.',
            ]);

            return response()->json([
                'application' => $existing->load(['jobListing.source', 'resume', 'statusHistories']),
            ], 201);
        }

        $application = Application::create($data);

        ApplicationStatusHistory::create([
            'application_id' => $application->id,
            'from_status' => null,
            'to_status' => $application->status,
            'notes' => 'Application created.',
        ]);

        return response()->json([
            'application' => $application->load(['jobListing.source', 'resume', 'statusHistories']),
        ], 201);
    }

    public function update(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application->user_id);

        $data = $request->validate([
            'resume_id' => ['nullable', 'integer', 'exists:resumes,id'],
            'applied_date' => ['nullable', 'date'],
            'follow_up_date' => ['nullable', 'date'],
            'interview_date' => ['nullable', 'date'],
            'reminder_at' => ['nullable', 'date'],
            'interview_notes' => ['nullable', 'string'],
            'cover_letter' => ['nullable', 'string'],
            'notes' => ['nullable', 'string'],
            'source' => ['nullable', 'string', 'max:80'],
            'external_application_url' => ['nullable', 'url', 'max:2048'],
        ]);

        if (array_key_exists('resume_id', $data) && $data['resume_id']) {
            $resume = \App\Models\Resume::find($data['resume_id']);
            if (! $resume || $resume->user_id !== $request->user()->id) {
                return response()->json([
                    'errors' => ['resume_id' => ['Resume does not belong to you.']],
                ], 422);
            }
        }

        $application->update($data);

        return response()->json([
            'application' => $application->fresh()->load(['jobListing.source', 'resume', 'statusHistories']),
        ]);
    }

    public function destroy(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application->user_id);
        $application->delete();

        return response()->json(['message' => 'Application deleted.']);
    }

    public function updateStatus(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application->user_id);

        $data = $request->validate([
            'status' => ['required', Rule::in(Application::STATUSES)],
            'notes' => ['nullable', 'string'],
        ]);

        $from = $application->status;
        $application->status = $data['status'];
        if ($data['status'] === 'applied' && ! $application->applied_date) {
            $application->applied_date = now()->toDateString();
        }
        $application->save();

        ApplicationStatusHistory::create([
            'application_id' => $application->id,
            'from_status' => $from,
            'to_status' => $application->status,
            'notes' => $data['notes'] ?? null,
        ]);

        return response()->json([
            'application' => $application->fresh()->load(['jobListing.source', 'resume', 'statusHistories']),
        ]);
    }

    public function actions(Request $request): JsonResponse
    {
        $user = $request->user();
        $apps = $user->applications()->with('jobListing')->get();

        $upcoming = [];
        $overdue = [];
        foreach ($apps as $app) {
            if ($app->follow_up_date && $app->follow_up_date->isPast() && ! $app->follow_up_date->isToday()) {
                $overdue[] = $app;
            } elseif ($app->follow_up_date) {
                $upcoming[] = $app;
            }
            if ($app->interview_date && $app->interview_date->isFuture()) {
                $upcoming[] = $app;
            }
        }

        return response()->json([
            'upcoming' => $upcoming,
            'overdue' => $overdue,
        ]);
    }

    protected function authorizeOwnership(Request $request, int $ownerId): void
    {
        abort_if($request->user()->id !== $ownerId, 403, 'Forbidden.');
    }
}
