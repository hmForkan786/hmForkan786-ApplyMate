<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Services\UpdateService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class UpdateController extends Controller
{
    public function __construct(private UpdateService $updateService) {}

    public function status(): JsonResponse
    {
        return response()->json($this->updateService->status());
    }

    public function check(Request $request): JsonResponse
    {
        $request->validate(['manifest_path' => ['nullable', 'string']]);

        return response()->json($this->updateService->checkForUpdates($request->string('manifest_path') ?: null));
    }

    public function verify(Request $request): JsonResponse
    {
        $request->validate([
            'package_path' => ['required', 'string'],
            'manifest' => ['required', 'array'],
        ]);

        return response()->json($this->updateService->verifyPackage($request->string('package_path'), $request->array('manifest')));
    }

    public function preflight(Request $request): JsonResponse
    {
        $request->validate([
            'package_path' => ['nullable', 'string'],
            'manifest' => ['required', 'array'],
        ]);

        return response()->json($this->updateService->preflight(
            $request->array('manifest'),
            $request->string('package_path') ?: null
        ));
    }

    public function download(Request $request): JsonResponse
    {
        $request->validate([
            'manifest' => ['required', 'array'],
            'target_directory' => ['nullable', 'string'],
        ]);

        $target = $request->string('target_directory') ?: storage_path('app/updates/downloads');

        return response()->json(['path' => $this->updateService->downloadUpdate($request->array('manifest'), $target)]);
    }

    public function install(Request $request): JsonResponse
    {
        $request->validate([
            'package_path' => ['required', 'string'],
            'manifest' => ['required', 'array'],
        ]);

        return response()->json($this->updateService->installUpdate($request->string('package_path'), $request->array('manifest')));
    }

    public function rollback(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'reason' => ['nullable', 'string', 'max:512'],
            'confirm' => ['required', 'in:ROLLBACK'],
        ]);

        return response()->json($this->updateService->rollback($validated['reason'] ?? null));
    }

    public function recover(): JsonResponse
    {
        return response()->json($this->updateService->recoverInterrupted());
    }
}
