<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Education;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class EducationController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        return response()->json([
            'educations' => $request->user()->educations()->latest()->get(),
        ]);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'institution' => ['required', 'string', 'max:255'],
            'degree' => ['required', 'string', 'max:255'],
            'field_of_study' => ['nullable', 'string', 'max:255'],
            'start_date' => ['nullable', 'date'],
            'end_date' => ['nullable', 'date', 'after_or_equal:start_date'],
            'description' => ['nullable', 'string', 'max:5000'],
        ]);

        $education = $request->user()->educations()->create($data);

        return response()->json(['education' => $education], 201);
    }

    public function update(Request $request, Education $education): JsonResponse
    {
        $this->authorizeOwnership($request, $education->user_id);

        $data = $request->validate([
            'institution' => ['sometimes', 'required', 'string', 'max:255'],
            'degree' => ['sometimes', 'required', 'string', 'max:255'],
            'field_of_study' => ['nullable', 'string', 'max:255'],
            'start_date' => ['nullable', 'date'],
            'end_date' => ['nullable', 'date', 'after_or_equal:start_date'],
            'description' => ['nullable', 'string', 'max:5000'],
        ]);

        $education->update($data);

        return response()->json(['education' => $education->fresh()]);
    }

    public function destroy(Request $request, Education $education): JsonResponse
    {
        $this->authorizeOwnership($request, $education->user_id);
        $education->delete();

        return response()->json(['message' => 'Education deleted.']);
    }

    protected function authorizeOwnership(Request $request, int $ownerId): void
    {
        abort_if($request->user()->id !== $ownerId, 403, 'Forbidden.');
    }
}
