<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\BackupRecord;
use App\Services\AuditLogger;
use App\Services\BackupService;
use App\Services\RestoreService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\Str;
use Symfony\Component\HttpFoundation\BinaryFileResponse;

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

        AuditLogger::record('backup.created', null, [
            'backup_id' => (string) ($result['backup_id'] ?? ''),
            'encrypted' => (bool) ($result['encrypted'] ?? false),
        ]);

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
        $validated = $request->validate([
            'path' => ['required', 'string'],
            'password' => ['nullable', 'string', 'max:500'],
        ]);

        return response()->json($this->backupService->verifyBackup(
            (string) $validated['path'],
            $validated['password'] ?? null,
        ));
    }

    public function restore(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'path' => ['required', 'string'],
            'mode' => ['nullable', 'in:full,database,files,settings'],
            'confirm' => ['required', 'in:RESTORE'],
            'password' => ['nullable', 'string', 'max:500'],
        ]);

        try {
            $result = $this->restoreService->restore(
                (string) $validated['path'],
                (string) ($validated['mode'] ?? 'full'),
                true,
                ['password' => $validated['password'] ?? null]
            );
        } catch (\RuntimeException|\InvalidArgumentException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        AuditLogger::record('backup.restored', null, [
            'mode' => (string) ($validated['mode'] ?? 'full'),
            'backup_path' => basename((string) $validated['path']),
        ]);

        return response()->json($result);
    }

    public function import(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'path' => ['required', 'string'],
            'password' => ['nullable', 'string', 'max:500'],
        ]);

        $source = (string) $validated['path'];
        if (! File::exists($source) || ! File::isFile($source)) {
            return response()->json(['message' => 'Backup archive not found.'], 422);
        }

        $verification = $this->backupService->verifyBackup($source, $validated['password'] ?? null);
        if (! ($verification['verified'] ?? false)) {
            $reason = $verification['error'] ?? 'verification_failed';

            return response()->json([
                'message' => $reason === 'encryption_password_required'
                    ? 'Encrypted backup: enter the backup password, then click Import again.'
                    : 'Backup archive rejected.',
                'reason' => $reason,
            ], 422);
        }

        $manifest = $verification['manifest'];
        $backupId = (string) $manifest['backup_id'];

        // Manifest identifiers become file names on import/export. Reject
        // traversal, separators and control characters before any write.
        if (preg_match('/^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$/', $backupId) !== 1 || str_contains($backupId, '..')) {
            return response()->json(['message' => 'Backup identifier is invalid.'], 422);
        }

        if (BackupRecord::where('backup_id', $backupId)->exists()) {
            return response()->json(['message' => 'Backup already imported.', 'backup_id' => $backupId], 409);
        }

        $directory = storage_path('app/backups/imported');
        File::ensureDirectoryExists($directory);
        $extension = str_ends_with($source, '.applymatebak') ? '.applymatebak' : '.zip';
        $target = $directory . DIRECTORY_SEPARATOR . $backupId . '-import-' . Str::random(6) . $extension;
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
        $safeId = preg_replace('/[^A-Za-z0-9._-]/', '_', (string) $record->backup_id) ?: 'backup';
        if (str_contains($safeId, '..')) {
            $safeId = hash('sha256', (string) $record->backup_id);
        }
        $target = $directory . DIRECTORY_SEPARATOR . $safeId . '.zip';
        if (File::exists($target)) {
            $target = $directory . DIRECTORY_SEPARATOR . $safeId . '-' . date('YmdHis') . '.zip';
        }
        File::copy((string) $record->archive_path, $target);

        return response()->json(['backup_id' => $record->backup_id, 'export_path' => $target]);
    }

    /**
     * Stream the archive for a browser "save as" download so the user picks
     * the destination folder/filename instead of hunting for a server path.
     * Plain .zip archives are verified first; encrypted .applymatebak files
     * are served as-is (they cannot be verified without the password).
     */
    public function download(string $backupId): BinaryFileResponse|JsonResponse
    {
        $record = BackupRecord::where('backup_id', $backupId)->firstOrFail();

        if (! File::exists((string) $record->archive_path)) {
            return response()->json(['message' => 'Backup archive is missing on disk.'], 404);
        }

        if (str_ends_with((string) $record->archive_path, '.zip')) {
            $verification = $this->backupService->verifyBackup((string) $record->archive_path);
            if (! ($verification['verified'] ?? false)) {
                return response()->json(['message' => 'Backup archive failed verification.'], 422);
            }
        }

        return response()->download(
            (string) $record->archive_path,
            basename((string) $record->archive_path),
        );
    }

    /**
     * Receive one chunk of a locally browsed backup archive for import.
     * Mirrors the update-package upload: the packaged PHP has no raised
     * upload limits, so the UI uploads in 1 MiB chunks and the assembled
     * file's path is then passed to import().
     */
    public function uploadChunk(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'upload_id' => ['required', 'string', 'regex:/^[A-Za-z0-9-]{8,64}$/'],
            'index' => ['required', 'integer', 'min:0'],
            'total' => ['required', 'integer', 'min:1', 'max:10000'],
            'chunk' => ['required', 'file', 'max:2048'],
        ]);

        if ($validated['index'] >= $validated['total']) {
            return response()->json(['message' => 'Chunk index out of range.'], 422);
        }

        $maxBytes = max(1, (int) config('backup.max_archive_bytes', 2147483648));
        if ((int) $validated['total'] * 1048576 > $maxBytes) {
            return response()->json(['message' => 'Upload exceeds the maximum archive size.'], 422);
        }

        Storage::disk('local')->putFileAs(
            'backups/import-uploads/'.$validated['upload_id'],
            $request->file('chunk'),
            sprintf('part-%06d', $validated['index']),
        );

        return response()->json([
            'upload_id' => $validated['upload_id'],
            'index' => $validated['index'],
            'total' => $validated['total'],
            'received' => true,
        ]);
    }

    public function uploadComplete(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'upload_id' => ['required', 'string', 'regex:/^[A-Za-z0-9-]{8,64}$/'],
            'total' => ['required', 'integer', 'min:1', 'max:10000'],
            'filename' => ['nullable', 'string', 'max:255'],
        ]);

        $disk = Storage::disk('local');
        $dir = 'backups/import-uploads/'.$validated['upload_id'];
        $missing = [];
        for ($i = 0; $i < $validated['total']; $i++) {
            if (! $disk->exists($dir.'/'.sprintf('part-%06d', $i))) {
                $missing[] = $i;
            }
        }
        if ($missing !== []) {
            return response()->json([
                'message' => 'Upload is incomplete; some chunks are missing.',
                'missing_chunks' => $missing,
            ], 422);
        }

        $extension = strtolower(pathinfo((string) ($validated['filename'] ?? ''), PATHINFO_EXTENSION)) === 'applymatebak'
            ? '.applymatebak'
            : '.zip';
        $destName = 'import-'.now()->format('YmdHis').'-'.Str::random(10).$extension;
        $dest = 'backups/imports/'.$destName;
        $disk->put($dest, '');

        $ctx = hash_init('sha256');
        $size = 0;
        $maxBytes = max(1, (int) config('backup.max_archive_bytes', 2147483648));
        $exceeded = false;
        $out = fopen($disk->path($dest), 'wb');
        if ($out === false) {
            return response()->json(['message' => 'Could not create the assembled archive file.'], 500);
        }
        try {
            for ($i = 0; $i < $validated['total']; $i++) {
                $in = fopen($disk->path($dir.'/'.sprintf('part-%06d', $i)), 'rb');
                if ($in === false) {
                    return response()->json(['message' => 'Could not read an uploaded chunk.'], 500);
                }
                while (! feof($in)) {
                    $buffer = fread($in, 1048576);
                    if ($buffer === false || $buffer === '') {
                        break;
                    }
                    if ($size + strlen($buffer) > $maxBytes) {
                        $exceeded = true;
                        fclose($in);
                        break 2;
                    }
                    hash_update($ctx, $buffer);
                    fwrite($out, $buffer);
                    $size += strlen($buffer);
                }
                fclose($in);
            }
        } finally {
            fclose($out);
        }

        if ($exceeded) {
            $disk->delete($dest);
            $disk->deleteDirectory($dir);

            return response()->json(['message' => 'Upload exceeds the maximum archive size.'], 422);
        }

        $disk->deleteDirectory($dir);

        $original = isset($validated['filename']) && $validated['filename'] !== ''
            ? preg_replace('/[^\w.\- ]/', '_', basename($validated['filename']))
            : $destName;

        return response()->json([
            'path' => $disk->path($dest),
            'filename' => $original,
            'size_bytes' => $size,
            'sha256' => hash_final($ctx),
        ]);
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
