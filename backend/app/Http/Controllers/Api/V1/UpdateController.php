<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Services\AuditLogger;
use App\Services\UpdateService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\Str;

class UpdateController extends Controller
{
    public function __construct(private UpdateService $updateService) {}

    public function status(): JsonResponse
    {
        return response()->json($this->updateService->status());
    }

    public function check(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'manifest_path' => ['nullable', 'string'],
            'manifest' => ['nullable', 'array'],
        ]);

        return response()->json($this->updateService->checkForUpdates(
            $request->string('manifest_path') ?: null,
            $validated['manifest'] ?? null,
        ));
    }

    /**
     * Receive one chunk of a locally browsed update package.
     *
     * The packaged PHP ships without php.ini upload overrides, so a single
     * multipart upload would be capped at PHP's 2M default. The desktop UI
     * therefore uploads the selected file in 1 MiB chunks; assembly and
     * SHA-256 verification happen in uploadComplete().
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

        $maxBytes = max(1, (int) config('updates.max_uncompressed_bytes', 2147483648));
        if ((int) $validated['total'] * 1048576 > $maxBytes) {
            return response()->json(['message' => 'Upload exceeds the maximum update package size.'], 422);
        }

        Storage::disk('local')->putFileAs(
            'updates/uploads/'.$validated['upload_id'],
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
        $dir = 'updates/uploads/'.$validated['upload_id'];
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

        $destName = 'update-'.now()->format('YmdHis').'-'.Str::random(10).'.zip';
        $dest = 'updates/uploads/'.$destName;
        $disk->put($dest, '');

        $ctx = hash_init('sha256');
        $size = 0;
        $maxBytes = max(1, (int) config('updates.max_uncompressed_bytes', 2147483648));
        $exceeded = false;
        $out = fopen($disk->path($dest), 'wb');
        if ($out === false) {
            return response()->json(['message' => 'Could not create the assembled package file.'], 500);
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

            return response()->json(['message' => 'Upload exceeds the maximum update package size.'], 422);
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

        $result = $this->updateService->installUpdate($request->string('package_path'), $request->array('manifest'));
        AuditLogger::record('update.installed', null, [
            'status' => (string) ($result['status'] ?? ''),
            'version' => (string) ($result['version'] ?? ''),
        ]);

        return response()->json($result);
    }

    public function rollback(Request $request): JsonResponse
    {
        $validated = $request->validate([
            'reason' => ['nullable', 'string', 'max:512'],
            'confirm' => ['required', 'in:ROLLBACK'],
        ]);

        $result = $this->updateService->rollback($validated['reason'] ?? null);
        AuditLogger::record('update.rollback', null, [
            'status' => (string) ($result['status'] ?? ''),
            'version' => (string) ($result['version'] ?? ''),
        ]);

        return response()->json($result);
    }

    public function recover(): JsonResponse
    {
        return response()->json($this->updateService->recoverInterrupted());
    }
}
