<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Resume;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\Str;

class ResumeController extends Controller
{
    private const MAX_KB = 5120; // 5 MB
    private const ALLOWED_MIMES = ['application/pdf', 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'];
    private const ALLOWED_EXTENSIONS = ['pdf', 'docx'];

    public function index(Request $request): JsonResponse
    {
        return response()->json([
            'resumes' => $request->user()->resumes()->latest()->get(),
        ]);
    }

    public function store(Request $request): JsonResponse
    {
        $request->validate([
            'file' => ['required', 'file', 'max:' . self::MAX_KB],
        ]);

        $file = $request->file('file');

        // Defense in depth: validate both extension and MIME type.
        $extension = strtolower($file->getClientOriginalExtension());
        if (! in_array($extension, self::ALLOWED_EXTENSIONS, true)) {
            return response()->json([
                'message' => 'Only PDF and DOCX files are allowed.',
                'errors' => ['file' => ['Unsupported file extension.']],
            ], 422);
        }

        $detectedMime = $file->getMimeType();
        $clientMime = $file->getClientMimeType();
        $detectedAllowed = in_array($detectedMime, self::ALLOWED_MIMES, true);
        $clientAllowed = in_array($clientMime, self::ALLOWED_MIMES, true);

        // PHP's fileinfo commonly reports a valid DOCX as application/zip.
        // Trust the declared MIME only when the OOXML package structure is real.
        if ($extension === 'docx' && $detectedMime === 'application/zip') {
            $clientAllowed = $clientAllowed && $this->isOoxmlDocument($file->getRealPath());
        }

        if (! $detectedAllowed && ! $clientAllowed) {
            return response()->json([
                'message' => 'Only PDF and DOCX files are allowed.',
                'errors' => ['file' => ['Unsupported file type.']],
            ], 422);
        }

        $mime = $detectedAllowed ? $detectedMime : $clientMime;

        $user = $request->user();
        $storedPath = $file->storeAs(
            'resumes/' . $user->id,
            Str::uuid() . '.' . $extension,
            'local'
        );

        $resume = $user->resumes()->create([
            'original_name' => $file->getClientOriginalName(),
            'stored_path' => $storedPath,
            'mime_type' => $mime,
            'size' => $file->getSize(),
        ]);

        return response()->json(['resume' => $resume], 201);
    }

    public function download(Request $request, Resume $resume): mixed
    {
        $this->authorizeOwnership($request, $resume->user_id);

        if (! Storage::disk('local')->exists($resume->stored_path)) {
            abort(404, 'File not found.');
        }

        return Storage::disk('local')->download($resume->stored_path, $resume->original_name, [
            'Content-Type' => $resume->mime_type,
        ]);
    }

    public function destroy(Request $request, Resume $resume): JsonResponse
    {
        $this->authorizeOwnership($request, $resume->user_id);

        Storage::disk('local')->delete($resume->stored_path);
        $resume->delete();

        return response()->json(['message' => 'Resume deleted.']);
    }

    private function isOoxmlDocument(string $path): bool
    {
        if (! class_exists(\ZipArchive::class)) {
            return false;
        }

        $zip = new \ZipArchive();
        if ($zip->open($path) !== true) {
            return false;
        }

        $found = $zip->locateName('word/document.xml') !== false;
        $zip->close();

        return $found;
    }

    protected function authorizeOwnership(Request $request, int $ownerId): void
    {
        abort_if($request->user()->id !== $ownerId, 403, 'Forbidden.');
    }
}
