<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\BackupRecord;
use App\Services\BackupService;
use App\Services\RestoreService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Str;

class BackupController extends Controller
{
    public function __construct(
        private BackupService $backupService,
        private RestoreService $restoreService,
    ) {}

    public function index(): JsonResponse
    {
        return response()->json([
            'data' => BackupRecord::query()
                ->orderByDesc('id')
                ->paginate(50)
                ->through(fn (BackupRecord $record) => $this->summary($record)),
        ]);
    }

    public function show(string $backupId): JsonResponse
    {
        $record = BackupRecord::where('backup_id', $backupId)->firstOrFail();

        return response()->json([
            'data' => array_merge($this->summary($record), [
                'manifest' => $record->manifest,
                'included_files' => $record->included_files,
            ]),
        ]);
    }

    public function create(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'destination' => ['nullable', 'string', 'max:500'],
            'encrypt' => ['nullable', 'boolean'],
            'password' => ['nullable', 'string', 'min:8', 'max:500'],
        ]);

        $result = $this->backupService->createBackup(
            isset($validated['destination']) ? (string) $validated['destination'] : null,
            [
                'encrypt' => $validated['encrypt'] ?? null,
                'password' => $validated['password'] ?? null,
            ]
        );

        return response()->json($result, 201);
    }

    public function status(): JsonResponse
    {
        return response()->json($this->backupService->status());
    }

    public function preview(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'path' => ['required', 'string', 'max:1000'],
            'password' => ['nullable', 'string', 'max:500'],
        ]);

        return response()->json($this->restoreService->preview(
            (string) $validated['path'],
            isset($validated['password']) ? (string) $validated['password'] : null
        ));
    }

    public function prune(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'confirm' => ['required', 'in:PRUNE'],
        ]);

        return response()->json($this->backupService->prune(true));
    }

    public function verify(Request $request): JsonResponse
    {
        $request->validate(['path' => ['required', 'string']]);

        return response()->json($this->backupService->verifyBackup($request->string('path')));
    }

    public function restore(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'path' => ['required', 'string'],
            'mode' => ['nullable', 'in:full,database,files,settings'],
            'confirm' => ['required', 'in:RESTORE'],
            'password' => ['nullable', 'string', 'max:500'],
        ]);

        $result = $this->restoreService->restore(
            (string) $validated['path'],
            (string) ($validated['mode'] ?? 'full'),
            true,
            ['password' => $validated['password'] ?? null]
        );

        return response()->json($result);
    }

    public function import(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'path' => ['required', 'string'],
        ]);

        $source = (string) $validated['path'];
        if (! File::exists($source) || ! File::isFile($source)) {
            return response()->json(['message' => 'Backup archive not found.'], 422);
        }

        $verification = $this->backupService->verifyBackup($source);
        if (! ($verification['verified'] ?? false)) {
            return response()->json([
                'message' => 'Backup archive rejected.',
                'reason' => $verification['error'] ?? 'verification_failed',
            ], 422);
        }

        $manifest = $verification['manifest'];
        $backupId = (string) $manifest['backup_id'];

        if (BackupRecord::where('backup_id', $backupId)->exists()) {
            return response()->json(['message' => 'Backup already imported.', 'backup_id' => $backupId], 409);
        }

        $directory = storage_path('app/backups/imported');
        File::ensureDirectoryExists($directory);
        $target = $directory . DIRECTORY_SEPARATOR . $backupId . '-import-' . Str::random(6) . '.zip';
        File::copy($source, $target);

        $record = BackupRecord::create([
            'backup_id' => $backupId,
            'status' => 'verified',
            'format_version' => (string) ($manifest['format_version'] ?? '1.0'),
            'application_version' => (string) ($manifest['application_version'] ?? ''),
            'archive_path' => $target,
            'size_bytes' => filesize($target),
            'database_driver' => $manifest['database']['driver'] ?? null,
            'manifest' => $manifest,
            'included_files' => $manifest['included_files'] ?? [],
            'verified_at' => now(),
        ]);

        return response()->json(['data' => $this->summary($record)], 201);
    }

    public function export(string $backupId): JsonResponse
    {
        $record = BackupRecord::where('backup_id', $backupId)->firstOrFail();

        if (! File::exists((string) $record->archive_path)) {
            return response()->json(['message' => 'Backup archive is missing on disk.'], 404);
        }

        $verification = $this->backupService->verifyBackup((string) $record->archive_path);
        if (! ($verification['verified'] ?? false)) {
            return response()->json(['message' => 'Backup archive failed verification.'], 422);
        }

        $directory = storage_path('app/backups/exports');
        File::ensureDirectoryExists($directory);
        $target = $directory . DIRECTORY_SEPARATOR . $record->backup_id . '.zip';
        if (File::exists($target)) {
            $target = $directory . DIRECTORY_SEPARATOR . $record->backup_id . '-' . date('YmdHis') . '.zip';
        }
        File::copy((string) $record->archive_path, $target);

        return response()->json(['backup_id' => $record->backup_id, 'export_path' => $target]);
    }

    private function summary(BackupRecord $record): array
    {
        return [
            'backup_id' => $record->backup_id,
            'status' => $record->status,
            'format_version' => $record->format_version,
            'application_version' => $record->application_version,
            'archive_path' => $record->archive_path,
            'size_bytes' => $record->size_bytes,
            'database_driver' => $record->database_driver,
            'file_count' => is_array($record->included_files) ? count($record->included_files) : 0,
            'verified_at' => $record->verified_at,
            'created_at' => $record->created_at,
        ];
    }
}
