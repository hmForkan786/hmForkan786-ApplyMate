<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Services\DocumentExportService;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\StreamedResponse;

class DocumentExportController extends Controller
{
    public function __construct(private DocumentExportService $exporter) {}

    public function coverLetterPdf(Request $request, Application $application)
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $binary = $this->exporter->coverLetterPdf($application);

        return response($binary, 200, [
            'Content-Type' => 'application/pdf',
            'Content-Disposition' => 'attachment; filename="cover-letter.pdf"',
        ]);
    }

    public function coverLetterDocx(Request $request, Application $application)
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $binary = $this->exporter->coverLetterDocx($application);

        return response($binary, 200, [
            'Content-Type' => 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
            'Content-Disposition' => 'attachment; filename="cover-letter.docx"',
        ]);
    }

    public function resumeDocx(Request $request, Application $application)
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $binary = $this->exporter->resumeDocx($application);

        return response($binary, 200, [
            'Content-Type' => 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
            'Content-Disposition' => 'attachment; filename="resume-draft.docx"',
        ]);
    }

    public function resumePdf(Request $request, Application $application)
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $binary = $this->exporter->resumePdf($application);

        return response($binary, 200, [
            'Content-Type' => 'application/pdf',
            'Content-Disposition' => 'attachment; filename="resume-draft.pdf"',
        ]);
    }
}
