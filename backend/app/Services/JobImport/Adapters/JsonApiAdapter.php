<?php

namespace App\Services\JobImport\Adapters;

use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use App\Services\JobImport\UrlSafety;
use App\Services\SourceValidationService;

class JsonApiAdapter implements JobSourceAdapter
{
    public function supports(string $type): bool
    {
        return in_array($type, ['json_api', 'api'], true);
    }

    public function fetch(JobSource $source): array
    {
        $config = $source->config ?? [];
        $url = $config['endpoint'] ?? $source->base_url;
        if (! $url || ! UrlSafety::isSafe($url)) {
            throw new \RuntimeException('Unsafe or missing endpoint URL.');
        }

        $result = app(SourceValidationService::class)->fetchPinned((string) $url);
        if (! ($result['ok'] ?? false) || ! isset($result['response'])) {
            throw new \RuntimeException('API request failed safely.');
        }
        $response = $result['response'];
        if (! $response->successful()) {
            throw new \RuntimeException('API request failed: ' . $response->status());
        }

        $data = $response->json();
        $items = $data['jobs'] ?? $data['data'] ?? (is_array($data) ? $data : []);

        $jobs = [];
        foreach ($items as $item) {
            $jobs[] = [
                'job_source_id' => $source->id,
                'title' => $item['title'] ?? $item['name'] ?? null,
                'company_name' => $item['company'] ?? $item['company_name'] ?? $source->name,
                'location' => $item['location'] ?? null,
                'country' => $item['country'] ?? null,
                'remote_type' => $item['remote_type'] ?? null,
                'employment_type' => $item['employment_type'] ?? null,
                'description' => $item['description'] ?? '',
                'requirements' => $item['requirements'] ?? null,
                'required_skills' => $item['required_skills'] ?? null,
                'preferred_skills' => $item['preferred_skills'] ?? null,
                'source_url' => $item['url'] ?? $item['source_url'] ?? null,
                'external_id' => $item['id'] ?? $item['external_id'] ?? null,
                'company_website' => $item['company_website'] ?? null,
                'salary' => $item['salary'] ?? null,
                'salary_min' => $item['salary_min'] ?? null,
                'salary_max' => $item['salary_max'] ?? null,
                'salary_currency' => $item['salary_currency'] ?? null,
                'salary_period' => $item['salary_period'] ?? null,
                'sponsorship_status' => $item['sponsorship_status'] ?? null,
                'sponsorship_evidence' => $item['sponsorship_evidence'] ?? null,
                'application_deadline' => $item['application_deadline'] ?? null,
                'expires_at' => $item['expires_at'] ?? null,
                'posted_at' => $item['posted_at'] ?? null,
            ];
        }

        return $jobs;
    }
}
