<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\JobImport;
use App\Models\JobSource;
use App\Services\JobImport\JobImportService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class JobSourceController extends Controller
{
    public function __construct(private JobImportService $importer) {}

    public function index(Request $request): JsonResponse
    {
        // Only the most recent imports are needed for the health summary, and
        // source configuration may contain credentials so it is hidden.
        $sources = JobSource::withCount('imports')
            ->with(['imports' => fn ($query) => $query->latest('id')->limit(5)])
            ->latest()
            ->get()
            ->each->makeHidden('config');

        return response()->json(['sources' => $sources]);
    }

    public function store(Request $request): JsonResponse
    {
        $rules = $this->baseRules();
        $rules += $this->configRules((string) $request->input('type'), true);

        $data = $request->validate($rules);
        $data['config'] = $this->sanitizeConfig($data['type'], $data['config'] ?? []);

        $source = JobSource::create($data);

        return response()->json(['source' => $source->makeHidden('config')], 201);
    }

    public function update(Request $request, JobSource $source): JsonResponse
    {
        $rules = $this->baseRules(true);

        // Only re-validate/sanitize configuration when it is actually sent;
        // otherwise an unchanged source keeps its existing configuration.
        if ($request->has('config')) {
            $rules += $this->configRules((string) $request->input('type', $source->type), true);
        }

        $data = $request->validate($rules);

        $finalType = $data['type'] ?? $source->type;

        // Official public boards require a verified identifier; block type
        // changes that would leave the source without its required config key.
        if (! array_key_exists('config', $data) && in_array($finalType, ['greenhouse', 'lever', 'ashby', 'workable'], true)) {
            $key = match ($finalType) {
                'greenhouse' => 'board_token',
                'lever' => 'company',
                'ashby' => 'board_name',
                'workable' => 'subdomain',
            };
            if (empty($source->config[$key])) {
                return response()->json([
                    'message' => match ($finalType) {
                        'greenhouse' => 'A board token is required for Greenhouse sources.',
                        'lever' => 'A company slug is required for Lever sources.',
                        'ashby' => 'A board name is required for Ashby sources.',
                        'workable' => 'A subdomain is required for Workable sources.',
                    },
                ], 422);
            }
        }

        if (array_key_exists('config', $data)) {
            $data['config'] = $this->sanitizeConfig($finalType, $data['config']);
        }

        $source->update($data);

        return response()->json(['source' => $source->fresh()->makeHidden('config')]);
    }

    public function destroy(Request $request, JobSource $source): JsonResponse
    {
        $source->delete();

        return response()->json(['message' => 'Source deleted.']);
    }

    public function import(Request $request, JobSource $source): JsonResponse
    {
        if (! $source->enabled) {
            return response()->json(['message' => 'Source is disabled.'], 422);
        }

        $import = $this->importer->import($source);

        return response()->json(['import' => $import]);
    }

    public function queueImport(Request $request, JobSource $source): JsonResponse
    {
        if (! $source->enabled) {
            return response()->json(['message' => 'Source is disabled.'], 422);
        }

        $active = \App\Models\JobImport::where('job_source_id', $source->id)
            ->whereIn('status', ['running', 'queued'])
            ->exists();
        if ($active) {
            return response()->json(['message' => 'An import is already running.'], 409);
        }

        \App\Jobs\RunJobSourceImport::dispatch($source->id);

        return response()->json(['message' => 'Import queued.'], 202);
    }

    public function retry(Request $request, JobSource $source): JsonResponse
    {
        if (! $source->enabled) {
            return response()->json(['message' => 'Source is disabled.'], 422);
        }

        $import = $this->importer->import($source);

        return response()->json(['import' => $import]);
    }

    public function schedule(Request $request, JobSource $source): JsonResponse
    {
        $data = $request->validate([
            'schedule_enabled' => ['required', 'boolean'],
            'schedule_interval_minutes' => ['nullable', 'integer', 'min:5'],
        ]);

        $source->update([
            'schedule_enabled' => $data['schedule_enabled'],
            'schedule_interval_minutes' => $data['schedule_interval_minutes'] ?? $source->schedule_interval_minutes,
            'next_run_at' => $data['schedule_enabled']
                ? now()->addMinutes($data['schedule_interval_minutes'] ?? $source->schedule_interval_minutes)
                : null,
        ]);

        return response()->json(['source' => $source->fresh()]);
    }

    public function importHistory(Request $request, JobSource $source): JsonResponse
    {
        return response()->json(['imports' => $source->imports()->latest('id')->limit(20)->get()]);
    }

    public function imports(Request $request): JsonResponse
    {
        $imports = JobImport::with(['jobSource' => fn ($query) => $query->select('id', 'name', 'type')])
            ->latest('id')
            ->limit(50)
            ->get();

        return response()->json(['imports' => $imports]);
    }

    /**
     * Base source rules shared by create/update.
     *
     * @return array<string,array<int,mixed>>
     */
    private function baseRules(bool $sometimes = false): array
    {
        $nameRule = $sometimes ? ['sometimes', 'required', 'string', 'max:255'] : ['required', 'string', 'max:255'];
        $typeRule = $sometimes
            ? ['sometimes', 'required', 'string', 'in:rss,atom,feed,json_api,api,greenhouse,lever,ashby,workable,manual']
            : ['required', 'string', 'in:rss,atom,feed,json_api,api,greenhouse,lever,ashby,workable,manual'];

        return [
            'name' => $nameRule,
            'type' => $typeRule,
            'website' => ['nullable', 'url', 'max:255'],
            'base_url' => ['nullable', 'url', 'max:2048'],
            'enabled' => ['boolean'],
            'config' => ['nullable', 'array'],
        ];
    }

    /**
     * Official job boards need a public identifier, not credentials. Validate
     * those identifiers and reject whitespace/special characters that could
     * alter the fixed request path.
     *
     * @return array<string,array<int,mixed>>
     */
    private function configRules(string $type, bool $required): array
    {
        $identifierRules = $required
            ? ['required', 'string', 'max:200', 'regex:/^[A-Za-z0-9._-]+$/']
            : ['nullable', 'string', 'max:200', 'regex:/^[A-Za-z0-9._-]+$/'];

        return match ($type) {
            'greenhouse' => ['config.board_token' => $identifierRules],
            'lever' => ['config.company' => $identifierRules],
            'ashby' => ['config.board_name' => $identifierRules],
            'workable' => ['config.subdomain' => $identifierRules],
            default => [],
        };
    }

    /**
     * Only persist configuration keys that the adapter actually consumes so
     * credentials or unrelated secrets are never stored on the source record.
     *
     * @param  array<string,mixed>|mixed  $config
     * @return array<string,string>
     */
    private function sanitizeConfig(string $type, mixed $config): array
    {
        $config = is_array($config) ? $config : [];

        return match ($type) {
            'greenhouse' => ['board_token' => trim((string) ($config['board_token'] ?? ''))],
            'lever' => ['company' => trim((string) ($config['company'] ?? ''))],
            'ashby' => ['board_name' => trim((string) ($config['board_name'] ?? ''))],
            'workable' => ['subdomain' => trim((string) ($config['subdomain'] ?? ''))],
            'rss', 'atom', 'feed' => isset($config['feed_url']) ? ['feed_url' => trim((string) $config['feed_url'])] : [],
            'json_api', 'api' => isset($config['endpoint']) ? ['endpoint' => trim((string) $config['endpoint'])] : [],
            default => [],
        };
    }
}
