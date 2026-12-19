<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\JobImport;
use App\Models\JobSource;
use App\Models\SourceAdapterVersion;
use App\Models\SourceDiscoveryResult;
use App\Models\SourceIntegration;
use App\Models\SourceSyncRun;
use App\Services\SourceDiscoveryService;
use App\Services\SourceDiagnosticsService;
use App\Services\SourceStructureAnalyzerService;
use App\Services\SourceHealthService;
use App\Services\SourceImportService;
use App\Services\SourceIntegrationManager;
use App\Services\SourceScheduleService;
use App\Services\SourceSyncService;
use App\Services\SourceValidationService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\UploadedFile;

class JobSourceLibraryController extends Controller
{
    public function dashboard(Request $request): JsonResponse
    {
        $userId = $request->user()->id;
        $query = JobSource::where('user_id', $userId);

        return response()->json([
            'total_sources' => (clone $query)->count(),
            'connected' => (clone $query)->where('lifecycle_status', 'CONNECTED')->count(),
            'pending_review' => (clone $query)->where('lifecycle_status', 'PENDING_REVIEW')->count(),
            'failed' => (clone $query)->where('lifecycle_status', 'FAILED')->count(),
            'active_syncs' => (clone $query)->where('lifecycle_status', 'SYNCING')->count(),
            'discovered_jobs' => (int) (clone $query)->sum('discovered_jobs_count'),
            'recent_syncs' => SourceSyncRun::where('user_id', $userId)->latest()->limit(10)->get(),
        ]);
    }

    public function index(Request $request): JsonResponse
    {
        $query = JobSource::where('user_id', $request->user()->id);
        if ($request->filled('status')) {
            $query->where('lifecycle_status', $request->string('status'));
        }
        if ($request->filled('search')) {
            $needle = '%' . $request->string('search') . '%';
            $query->where(fn ($q) => $q->where('name', 'like', $needle)->orWhere('canonical_url', 'like', $needle));
        }

        return response()->json(['data' => $query->latest()->paginate(50)]);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'website_url' => ['required', 'string', 'max:1000'],
            'website_name' => ['nullable', 'string', 'max:255'],
            'category' => ['nullable', 'string', 'max:80'],
            'country' => ['nullable', 'string', 'max:20'],
            'notes' => ['nullable', 'string', 'max:5000'],
            'preferred_integration_method' => ['nullable', 'string', 'max:30'],
        ]);
        $service = app(SourceImportService::class);
        $canonical = $service->canonicalUrl($data['website_url']);
        if ($canonical === null) {
            return response()->json(['message' => 'Invalid website URL.'], 422);
        }
        $validation = app(SourceValidationService::class)->checkUrl($canonical);
        if (! $validation['ok']) {
            return response()->json(['message' => 'Website rejected.', 'reason' => $validation['reason']], 422);
        }
        if (JobSource::where('user_id', $request->user()->id)->where('canonical_url', $canonical)->exists()) {
            return response()->json(['message' => 'Source already exists.'], 409);
        }
        $source = JobSource::create([
            'user_id' => $request->user()->id,
            'name' => ($data['website_name'] ?? null) ?: (parse_url($canonical, PHP_URL_HOST) ?: 'Website'),
            'canonical_url' => $canonical,
            'base_url' => $canonical,
            'source_category' => $data['category'] ?? null,
            'country_or_region' => $data['country'] ?? null,
            'user_notes' => $data['notes'] ?? null,
            'discovery_method' => 'MANUAL',
            'verification_status' => 'UNVERIFIED',
            'lifecycle_status' => 'PENDING_REVIEW',
            'integration_method' => $data['preferred_integration_method'] ?? 'NONE',
        ]);

        return response()->json(['data' => $source], 201);
    }

    public function show(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);

        return response()->json(['data' => $jobSource->load(['integrations', 'syncRuns', 'healthChecks'])]);
    }

    public function update(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate([
            'name' => ['sometimes', 'string', 'max:255'],
            'source_category' => ['nullable', 'string', 'max:80'],
            'country_or_region' => ['nullable', 'string', 'max:20'],
            'job_categories' => ['nullable', 'array'],
            'job_types' => ['nullable', 'array'],
            'work_mode_coverage' => ['nullable', 'array'],
            'description' => ['nullable', 'string', 'max:5000'],
            'user_notes' => ['nullable', 'string', 'max:5000'],
            'priority' => ['nullable', 'integer', 'min:0', 'max:1000000'],
        ]);
        $jobSource->update($data);

        return response()->json(['data' => $jobSource->fresh()]);
    }

    public function destroy(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $jobSource->update(['lifecycle_status' => 'DISABLED', 'schedule_enabled' => false]);
        $jobSource->delete();

        return response()->json(['deleted' => true, 'jobs_preserved' => true]);
    }

    public function importPreview(Request $request): JsonResponse
    {
        $request->validate(['sheet' => ['nullable', 'string', 'max:120']]);
        if (! $request->hasFile('file')) {
            $upload = $request->file('file');
            $uploadError = $upload instanceof UploadedFile
                ? $upload->getError()
                : ($_FILES['file']['error'] ?? null);
            if (in_array($uploadError, [UPLOAD_ERR_INI_SIZE, UPLOAD_ERR_FORM_SIZE], true)) {
                return response()->json([
                    'message' => 'The file exceeds the server upload limit (maximum 10 MB).',
                ], 413);
            }
            if ($uploadError === UPLOAD_ERR_PARTIAL) {
                return response()->json(['message' => 'The file upload was interrupted. Please try again.'], 422);
            }

            return response()->json(['message' => 'File is required.'], 422);
        }

        return response()->json(app(SourceImportService::class)->preview(
            $request->user()->id,
            $request->file('file'),
            $request->string('sheet') ?: null,
        ));
    }

    public function importConfirm(Request $request): JsonResponse
    {
        $data = $request->validate([
            'rows' => ['required', 'array'],
            'confirm' => ['required', 'in:IMPORT'],
        ]);
        $batchSource = JobSource::firstOrCreate(
            ['user_id' => $request->user()->id, 'name' => 'Bulk Import'],
            ['lifecycle_status' => 'PENDING_REVIEW', 'verification_status' => 'UNVERIFIED',
                'integration_method' => 'NONE', 'discovery_method' => 'CSV_IMPORT']
        );
        $import = JobImport::create([
            'job_source_id' => $batchSource->id, 'status' => 'running', 'started_at' => now(),
        ]);

        return response()->json(app(SourceImportService::class)->confirm($request->user()->id, $import, $data['rows']));
    }

    public function template(): JsonResponse
    {
        return response()->json([
            'csv' => app(SourceImportService::class)->templateCsv(),
            'filename' => 'applymate-sources-template.csv',
        ]);
    }

    public function templateFile(string $format)
    {
        if (! in_array($format, ['csv', 'xlsx'], true)) {
            abort(404);
        }
        $service = app(SourceImportService::class);
        if ($format === 'csv') {
            return response()->streamDownload(
                fn () => print($service->templateCsv()),
                'applymate-sources-template.csv',
                ['Content-Type' => 'text/csv; charset=UTF-8'],
            );
        }
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-template-');
        try {
            $content = $service->templateXlsx((string) $path);
        } finally {
            @unlink((string) $path);
        }

        return response()->streamDownload(
            fn () => print($content),
            'applymate-sources-template.xlsx',
            ['Content-Type' => 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'],
        );
    }

    public function importReport(Request $request)
    {
        $data = $request->validate([
            'preview' => ['required', 'array'],
            'format' => ['required', 'in:csv,xlsx'],
        ]);
        $service = app(SourceImportService::class);
        if ($data['format'] === 'csv') {
            return response()->streamDownload(
                fn () => print($service->csvReport($data['preview'])),
                'applymate-source-import-report.csv',
                ['Content-Type' => 'text/csv; charset=UTF-8'],
            );
        }
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-report-');
        try {
            $content = $service->reportXlsx($data['preview'], (string) $path);
        } finally {
            @unlink((string) $path);
        }

        return response()->streamDownload(
            fn () => print($content),
            'applymate-source-import-report.xlsx',
            ['Content-Type' => 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'],
        );
    }

    public function discover(Request $request): JsonResponse
    {
        $data = $request->validate(['query' => ['required', 'string', 'max:500']]);

        return response()->json(app(SourceDiscoveryService::class)->discover($request->user()->id, $data['query']));
    }

    public function discoveryDecision(Request $request, SourceDiscoveryResult $result): JsonResponse
    {
        $data = $request->validate(['decision' => ['required', 'in:APPROVED,REJECTED,SAVED']]);

        return response()->json(app(SourceDiscoveryService::class)->decide(
            $request->user()->id, $result->id, $data['decision']
        ));
    }

    public function validateWebsite(Request $request): JsonResponse
    {
        $data = $request->validate(['url' => ['required', 'string', 'max:1000']]);

        return response()->json(app(SourceValidationService::class)->validate($data['url']));
    }

    public function diagnose(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);

        return response()->json(app(SourceDiagnosticsService::class)->diagnose($jobSource));
    }

    public function testConnection(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate([
            'integration_method' => ['nullable', 'string', 'max:30'],
            'spec' => ['nullable', 'array'],
        ]);

        return response()->json(app(SourceHealthService::class)->test($jobSource, array_merge(
            $data['spec'] ?? [],
            ['integration_method' => $data['integration_method'] ?? $jobSource->integration_method]
        )));
    }

    public function integrate(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate([
            'integration_method' => ['required', 'string', 'max:30'],
            'spec' => ['required', 'array'],
            'credentials' => ['nullable', 'array'],
        ]);
        $integration = app(SourceIntegrationManager::class)->saveIntegration(
            $jobSource, $data['integration_method'], $data['spec'], $data['credentials'] ?? []
        );
        app(SourceIntegrationManager::class)->transition($jobSource, 'INTEGRATION_READY');

        return response()->json(['data' => $integration]);
    }

    public function connect(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate([
            'evidence' => ['required', 'array'],
            'confirm' => ['required', 'in:CONNECT'],
        ]);
        app(SourceIntegrationManager::class)->transition($jobSource, 'CONNECTED', $data['evidence']);

        return response()->json(['data' => $jobSource->fresh()]);
    }

    public function sync(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);

        return response()->json(app(SourceSyncService::class)->sync($jobSource));
    }

    public function schedule(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate(['interval' => ['required', 'string', 'max:40']]);

        return response()->json(['data' => app(SourceScheduleService::class)->configure($jobSource, $data['interval'])]);
    }

    public function analyzeStructure(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $data = $request->validate([
            'html' => ['required', 'string', 'max:262144'],
            'fixture_html' => ['nullable', 'string', 'max:262144'],
            'mode' => ['required', 'in:deterministic,ai'],
            'consent' => ['nullable', 'string', 'max:60'],
            'source_integration_id' => ['nullable', 'integer'],
        ]);
        $analyzer = app(SourceStructureAnalyzerService::class);

        if ($data['mode'] === 'deterministic') {
            return response()->json($analyzer->deterministic($data['html'], $jobSource));
        }

        if (empty($data['fixture_html'])) {
            return response()->json(['message' => 'A fixture is required for AI suggestions.'], 422);
        }
        $integrationId = isset($data['source_integration_id'])
            ? SourceIntegration::where('id', $data['source_integration_id'])
                ->where('user_id', $request->user()->id)
                ->where('job_source_id', $jobSource->id)
                ->value('id')
            : null;

        try {
            return response()->json($analyzer->aiSuggest(
                $request->user(),
                $data['html'],
                $data['fixture_html'],
                (string) ($data['consent'] ?? ''),
                $jobSource,
                $integrationId,
            ));
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }
    }

    public function approveAdapter(Request $request, SourceAdapterVersion $adapterVersion): JsonResponse
    {
        $data = $request->validate([
            'fixture_html' => ['required', 'string', 'max:262144'],
            'confirm' => ['required', 'in:APPROVE_ADAPTER'],
        ]);
        if ((int) $adapterVersion->user_id !== (int) $request->user()->id) {
            abort(404);
        }
        $integration = $adapterVersion->source_integration_id
            ? SourceIntegration::where('id', $adapterVersion->source_integration_id)
                ->where('user_id', $request->user()->id)->first()
            : null;
        $source = $integration ? JobSource::find($integration->job_source_id) : null;
        if ($integration && (! $source || (int) $source->user_id !== (int) $request->user()->id)) {
            abort(404);
        }

        try {
            return response()->json(app(SourceStructureAnalyzerService::class)->approve(
                $request->user()->id,
                $adapterVersion->id,
                $data['fixture_html'],
                $data['confirm'],
                $source,
            ));
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }
    }

    public function toggleAdapter(Request $request, SourceAdapterVersion $adapterVersion): JsonResponse
    {
        $data = $request->validate(['enabled' => ['required', 'boolean']]);
        if ((int) $adapterVersion->user_id !== (int) $request->user()->id) {
            abort(404);
        }
        if (! $adapterVersion->approved) {
            return response()->json(['message' => 'Only approved adapter versions can be toggled.'], 422);
        }
        $adapterVersion->update(['enabled' => $data['enabled']]);

        return response()->json(['data' => $adapterVersion->fresh()]);
    }

    public function adapters(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);
        $userId = $request->user()->id;
        $ids = SourceIntegration::where('job_source_id', $jobSource->id)
            ->where('user_id', $userId)
            ->pluck('id');

        return response()->json(['data' => SourceAdapterVersion::where(function ($query) use ($ids, $userId): void {
            $query->whereIn('source_integration_id', $ids)
                ->orWhere(function ($unlinked) use ($userId): void {
                    $unlinked->where('user_id', $userId)->whereNull('source_integration_id');
                });
        })->latest()->get()]);
    }

    public function syncRuns(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);

        return response()->json(['data' => $jobSource->syncRuns()->latest()->paginate(50)]);
    }

    public function healthChecks(Request $request, JobSource $jobSource): JsonResponse
    {
        $this->authorizeSource($request, $jobSource);

        return response()->json(['data' => $jobSource->healthChecks()->latest()->paginate(50)]);
    }

    private function authorizeSource(Request $request, JobSource $source): void
    {
        if ((int) $source->user_id !== (int) $request->user()->id) {
            abort(404);
        }
    }
}
