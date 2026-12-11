<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Experience;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ExperienceController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        return response()->json([
            'experiences' => $request->user()->experiences()->latest()->get(),
        ]);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'company' => ['required', 'string', 'max:255'],
            'title' => ['required', 'string', 'max:255'],
            'location' => ['nullable', 'string', 'max:255'],
            'start_date' => ['required', 'date'],
            'end_date' => ['nullable', 'date', 'after_or_equal:start_date'],
            'is_current' => ['boolean'],
            'description' => ['nullable', 'string', 'max:5000'],
        ]);

        if (! empty($data['is_current'])) {
            $data['end_date'] = null;
        }

        $experience = $request->user()->experiences()->create($data);

        return response()->json(['experience' => $experience], 201);
    }

    public function update(Request $request, Experience $experience): JsonResponse
    {
        $this->authorizeOwnership($request, $experience->user_id);

        $data = $request->validate([
            'company' => ['sometimes', 'required', 'string', 'max:255'],
            'title' => ['sometimes', 'required', 'string', 'max:255'],
            'location' => ['nullable', 'string', 'max:255'],
            'start_date' => ['sometimes', 'required', 'date'],
            'end_date' => ['nullable', 'date', 'after_or_equal:start_date'],
            'is_current' => ['boolean'],
            'description' => ['nullable', 'string', 'max:5000'],
        ]);

        if (array_key_exists('is_current', $data) && $data['is_current']) {
            $data['end_date'] = null;
        }

        $experience->update($data);

        return response()->json(['experience' => $experience->fresh()]);
    }

    public function destroy(Request $request, Experience $experience): JsonResponse
    {
        $this->authorizeOwnership($request, $experience->user_id);
        $experience->delete();

        return response()->json(['message' => 'Experience deleted.']);
    }

    protected function authorizeOwnership(Request $request, int $ownerId): void
    {
        abort_if($request->user()->id !== $ownerId, 403, 'Forbidden.');
    }
}
