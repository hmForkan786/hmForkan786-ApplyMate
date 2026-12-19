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
        $isPdf = $detectedMime === 'application/pdf';
        // PHP's fileinfo commonly reports a valid DOCX as application/zip;
        // verify the OOXML package structure instead of trusting metadata.
        // The client-declared MIME is never consulted: it is attacker-controlled.
        // Only inspect ZIP structure for .docx uploads.
        $isDocx = $extension === 'docx'
            && ($detectedMime === 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
                || $this->isOoxmlDocument((string) $file->getRealPath()));

        // Content and extension must agree. A PDF renamed to .docx (or vice
        // versa) is rejected rather than stored with misleading metadata.
        $detected = match (true) {
            $isPdf && $extension === 'pdf' => 'pdf',
            $isDocx && $extension === 'docx' => 'docx',
            default => null,
        };

        if ($detected === null) {
            return response()->json([
                'message' => 'Only PDF and DOCX files are allowed.',
                'errors' => ['file' => ['Unsupported file type.']],
            ], 422);
        }

        $mime = $detected === 'pdf'
            ? 'application/pdf'
            : 'application/vnd.openxmlformats-officedocument.wordprocessingml.document';

        $user = $request->user();
        $storedPath = $file->storeAs(
            'resumes/' . $user->id,
            Str::uuid() . '.' . $detected,
            'local'
        );
        if ($storedPath === false) {
            return response()->json(['message' => 'Unable to store the uploaded file.'], 500);
        }

        $resume = $user->resumes()->create([
            'original_name' => $this->safeOriginalName($file->getClientOriginalName()),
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
            'X-Content-Type-Options' => 'nosniff',
            'Content-Security-Policy' => "sandbox; default-src 'none'",
        ]);
    }

    public function destroy(Request $request, Resume $resume): JsonResponse
    {
        $this->authorizeOwnership($request, $resume->user_id);

        Storage::disk('local')->delete($resume->stored_path);
        $resume->delete();

        return response()->json(['message' => 'Resume deleted.']);
    }

    /** Keep only a display-safe basename; the stored path is a random UUID. */
    private function safeOriginalName(string $name): string
    {
        $name = basename(str_replace('\\', '/', $name));
        $name = preg_replace('/[\x00-\x1f\x7f]/', '', $name) ?? '';
        $name = trim($name);

        return $name === '' ? 'resume' : mb_substr($name, 0, 255);
    }

    private function isOoxmlDocument(string $path): bool
    {
        if ($path === '' || ! is_file($path) || ! class_exists(\ZipArchive::class)) {
            return false;
        }

        $zip = new \ZipArchive();
        if (@$zip->open($path) !== true) {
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
