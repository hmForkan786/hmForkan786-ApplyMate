<?php

namespace App\Services\JobImport;

use App\Models\JobImport;
use App\Models\JobListing;
use App\Models\JobSource;
use App\Services\JobImport\Contracts\JobSourceAdapter;
use Illuminate\Database\QueryException;
use Illuminate\Http\Client\ConnectionException;

class JobImportService
{
    public function __construct(private JobSourceAdapterFactory $factory) {}

    /**
     * Import a source and record diagnostics on both the import row and the
     * source health fields. Repeated runs are safe: duplicate detection
     * updates the existing listing instead of creating a new record.
     */
    public function import(JobSource $source, ?JobImport $existingImport = null): JobImport
    {
        $start = microtime(true);
        $import = $existingImport ?? JobImport::create([
            'job_source_id' => $source->id,
            'status' => 'running',
            'started_at' => now(),
        ]);

        if ($existingImport) {
            $import->update(['status' => 'running', 'started_at' => now()]);
        }

        $errors = [];
        $errorCategories = [];
        $imported = 0;
        $updated = 0;
        $duplicates = 0;
        $skipped = 0;
        $validationFailed = 0;
        $errorCount = 0;

        try {
            $adapter = $this->factory->for($source->type);
            if (! $adapter) {
                throw new \RuntimeException('No adapter for source type: ' . $source->type);
            }

            $items = $adapter->fetch($source);

            foreach ($items as $item) {
                try {
                    $normalized = $this->normalize($item, $source);

                    // Required-field validation happens before any write. The
                    // skipped item is still visible in diagnostics.
                    if (empty($normalized['title']) || empty($normalized['company_name']) || empty($normalized['description'])) {
                        $skipped++;
                        $validationFailed++;
                        $this->bumpCategory($errorCategories, 'validation');
                        $errors[] = 'Skipped item missing required fields (title, company, description).';
                        continue;
                    }

                    $existing = $this->findExisting($normalized);
                    if ($existing) {
                        $existing->update($this->updatePayload($existing, $normalized, $source));
                        $updated++;
                        $duplicates++;
                    } else {
                        JobListing::create($normalized);
                        $imported++;
                    }
                } catch (\Throwable $e) {
                    $errorCount++;
                    $category = $this->categorize($e);
                    $this->bumpCategory($errorCategories, $category);
                    $errors[] = '[' . $category . '] ' . $e->getMessage();
                }
            }

            $status = ($errorCount > 0 || $validationFailed > 0) ? 'completed_with_errors' : 'completed';
        } catch (\Throwable $e) {
            $status = 'failed';
            $errorCount++;
            $category = $this->categorize($e);
            $this->bumpCategory($errorCategories, $category);
            $errors[] = '[' . $category . '] ' . $e->getMessage();
        }

        $durationMs = (int) round((microtime(true) - $start) * 1000);

        $import->update([
            'status' => $status,
            'imported_count' => $imported,
            'updated_count' => $updated,
            'duplicate_count' => $duplicates,
            'skipped_count' => $skipped,
            'validation_failed_count' => $validationFailed,
            'error_count' => $errorCount,
            'errors' => $errors,
            'error_categories' => $errorCategories ?: null,
            'duration_ms' => $durationMs,
            'finished_at' => now(),
        ]);

        // A failed run increments the streak; any completed run recovers the
        // source and records the last successful import timestamp.
        $failures = $status === 'failed' ? ((int) $source->consecutive_failures + 1) : 0;
        $succeeded = in_array($status, ['completed', 'completed_with_errors'], true);

        $source->update([
            'last_import_status' => $status,
            'last_imported_at' => now(),
            'last_success_at' => $succeeded ? now() : $source->last_success_at,
            'error_summary' => $errors ? implode('; ', array_slice($errors, 0, 5)) : null,
            'consecutive_failures' => $failures,
            'health_status' => $status === 'failed'
                ? ($failures >= 3 ? 'unhealthy' : 'degraded')
                : 'healthy',
        ]);

        return $import->fresh();
    }

    /**
     * Convert a raw adapter item into a normalized listing payload. Fields are
     * only filled when the source supplied evidence; nothing is fabricated.
     */
    private function normalize(array $item, JobSource $source): array
    {
        $url = $this->cleanText($item['source_url'] ?? null);
        $urlHash = $url ? hash('sha256', strtolower(rtrim(preg_replace('#\?.*$#', '', $url), '/'))) : null;

        $title = $this->cleanText($item['title'] ?? null);
        $company = $this->cleanText($item['company_name'] ?? $source->name) ?? '';
        $location = $this->cleanText($item['location'] ?? null);
        $country = $this->cleanText($item['country'] ?? null);
        $description = $this->cleanDescription($item['description'] ?? null);

        // Data-quality assessment for fields that cannot be derived reliably.
        $issues = [];
        if ($title === null) $issues[] = 'missing_title';
        if ($company === '') $issues[] = 'missing_company';
        if ($description === '') $issues[] = 'missing_description';
        if ($location === null && $country === null) $issues[] = 'missing_location';
        if (empty($item['employment_type'])) $issues[] = 'missing_employment_type';

        $quality = empty($issues) ? 'complete' : (count($issues) <= 2 ? 'partial' : 'incomplete');

        // Normalized company + title + location duplicate key.
        $dedupHash = JobListing::dedupHashFor($company, $title, $location);
        $contentHash = app(\App\Services\JobDeduplicationService::class)->contentHash([
            'company_name' => $company,
            'title' => $title,
            'location' => $location,
            'description' => $description,
        ]);

        $employmentType = $this->normalizeEmploymentType($item['employment_type'] ?? null);
        $remoteType = $this->normalizeRemoteType($item['remote_type'] ?? null, $title, $description);
        [$salaryMin, $salaryMax] = $this->normalizeSalary($item);

        return [
            'job_source_id' => $source->id,
            'title' => $title,
            'company_name' => $company,
            'company_website' => $this->cleanText($item['company_website'] ?? null),
            'location' => $location,
            'country' => $country,
            'remote_type' => $remoteType,
            'employment_type' => $employmentType,
            'salary_min' => $salaryMin,
            'salary_max' => $salaryMax,
            'salary_currency' => $this->cleanText($item['salary_currency'] ?? null),
            'salary_period' => $this->cleanText($item['salary_period'] ?? null),
            'description' => $description,
            'requirements' => $this->cleanDescription($item['requirements'] ?? null) ?: null,
            'required_skills' => $this->normalizeStringArray($item['required_skills'] ?? null),
            'preferred_skills' => $this->normalizeStringArray($item['preferred_skills'] ?? null),
            'application_deadline' => $this->normalizeDate($item['application_deadline'] ?? null),
            'expires_at' => $this->normalizeDate($item['expires_at'] ?? null),
            'source_url' => $url,
            'url_hash' => $urlHash,
            'dedup_hash' => $dedupHash,
            'content_hash' => $contentHash,
            'external_id' => $this->cleanText($item['external_id'] ?? null),
            'sponsorship_status' => $this->normalizeSponsorship($item['sponsorship_status'] ?? null),
            'sponsorship_evidence' => $this->cleanText($item['sponsorship_evidence'] ?? null),
            'posted_at' => $this->normalizeDateTime($item['posted_at'] ?? null),
            'data_quality' => $quality,
            'quality_issues' => $issues ?: null,
        ];
    }

    /**
     * Locate an existing listing using the existing source identifiers first,
     * then the normalized company/title/location hash as a fallback.
     */
    private function findExisting(array $data): ?JobListing
    {
        if (! empty($data['job_source_id']) && ! empty($data['external_id'])) {
            $existing = JobListing::where('job_source_id', $data['job_source_id'])
                ->where('external_id', $data['external_id'])
                ->first();
            if ($existing) {
                return $existing;
            }
        }

        if (! empty($data['url_hash'])) {
            $existing = JobListing::where('url_hash', $data['url_hash'])->first();
            if ($existing) {
                return $existing;
            }
        }

        // The fallback can safely merge cross-source duplicates when a location
        // is present. Without a location we restrict it to the same source to
        // avoid merging unrelated roles that share a company and title.
        if (! empty($data['dedup_hash'])) {
            $query = JobListing::where('dedup_hash', $data['dedup_hash']);
            if (empty($data['location'])) {
                $query->where('job_source_id', $data['job_source_id']);
            }

            return $query->first();
        }

        return null;
    }

    /**
     * When a duplicate is found from another source, keep the original source
     * provenance and identifier while refreshing the job content.
     */
    private function updatePayload(JobListing $existing, array $normalized, JobSource $source): array
    {
        if ($existing->job_source_id !== null && (int) $existing->job_source_id !== (int) $source->id) {
            unset(
                $normalized['job_source_id'],
                $normalized['external_id'],
                $normalized['source_url'],
                $normalized['url_hash'],
            );
        }

        return $normalized;
    }

    /**
     * @return list<string>|null
     */
    private function normalizeStringArray(mixed $value): ?array
    {
        if (! is_array($value)) {
            return null;
        }

        $items = [];
        foreach ($value as $entry) {
            if (! is_scalar($entry)) {
                continue;
            }
            $text = trim((string) $entry);
            if ($text !== '' && strlen($text) <= 60) {
                $items[] = $text;
            }
        }

        $items = array_values(array_unique($items));

        return $items === [] ? null : $items;
    }

    private function cleanText(mixed $value): ?string
    {
        if (! is_scalar($value)) {
            return null;
        }

        $text = preg_replace('/\s+/', ' ', trim((string) $value));

        return ($text === null || $text === '') ? null : $text;
    }

    private function cleanDescription(mixed $value): string
    {
        if (! is_scalar($value)) {
            return '';
        }

        // Preserve paragraph breaks while collapsing runs of horizontal space.
        $text = preg_replace('/[ \t]+/', ' ', trim((string) $value));

        return trim($text ?? '');
    }

    private function normalizeEmploymentType(mixed $value): ?string
    {
        $value = $this->cleanText($value);
        if ($value === null) {
            return null;
        }

        $key = preg_replace('/[_\s]+/', '-', strtolower($value));
        $map = [
            'full-time' => 'full-time',
            'fulltime' => 'full-time',
            'part-time' => 'part-time',
            'parttime' => 'part-time',
            'contract' => 'contract',
            'contractor' => 'contract',
            'fixed-term' => 'contract',
            'temporary' => 'contract',
            'temp' => 'contract',
            'internship' => 'internship',
            'intern' => 'internship',
            'co-op' => 'internship',
            'coop' => 'internship',
            'freelance' => 'freelance',
            'casual' => 'casual',
            'permanent' => 'permanent',
        ];

        return $map[$key] ?? $value;
    }

    /**
     * Classify remote work only from an explicit adapter value or wording that
     * actually appears in the title/description. No country-based inference.
     */
    private function normalizeRemoteType(mixed $value, ?string $title, string $description): ?string
    {
        $value = $this->cleanText($value);
        if ($value !== null) {
            $key = preg_replace('/[_\s]+/', '-', strtolower($value));
            $map = [
                'remote' => 'remote',
                'remote-first' => 'remote',
                'fully-remote' => 'remote',
                'work-from-home' => 'remote',
                'wfh' => 'remote',
                'hybrid' => 'hybrid',
                'hybrid-remote' => 'hybrid',
                'partially-remote' => 'hybrid',
                'on-site' => 'on_site',
                'onsite' => 'on_site',
                'in-office' => 'on_site',
                'office' => 'on_site',
            ];

            return $map[$key] ?? null;
        }

        $text = strtolower(($title ?? '') . ' ' . $description);

        // Check the more specific arrangements first so "hybrid, not fully
        // remote" is not misclassified as remote.
        if (preg_match('/\bhybrid\b/', $text)) {
            return 'hybrid';
        }
        if (preg_match('/\b(on[-\s]?site|in[-\s]?office)\b/', $text)) {
            return 'on_site';
        }
        if (preg_match('/\b(remote|work from home|wfh)\b/', $text)) {
            return 'remote';
        }

        return null;
    }

    /**
     * Parse a reliable salary range from either numeric fields or a simple
     * "80000-120000" / "80k - 120k" string. Unrecognized values stay null.
     *
     * @return array{0: int|null, 1: int|null}
     */
    private function normalizeSalary(array $item): array
    {
        $salaryMin = is_numeric($item['salary_min'] ?? null) ? (int) $item['salary_min'] : null;
        $salaryMax = is_numeric($item['salary_max'] ?? null) ? (int) $item['salary_max'] : null;
        $salary = $this->cleanText($item['salary'] ?? null);

        if ($salary !== null && ($salaryMin === null || $salaryMax === null)) {
            // Currency symbols are not part of the numeric range, and may
            // appear before either bound ("$80,000 - $120,000").
            $salary = str_replace(['$', '€', '£', '¥'], '', $salary);

            if (preg_match('/(\d[\d,]*(?:\.\d+)?)\s*([kK])?\s*(?:-|–|—|\bto\b)\s*(\d[\d,]*(?:\.\d+)?)\s*([kK])?/', $salary, $m)) {
                $min = (float) str_replace(',', '', $m[1]);
                $max = (float) str_replace(',', '', $m[3]);

                if (! empty($m[2]) || ! empty($m[4])) {
                    $min *= 1000;
                    $max *= 1000;
                }

                $salaryMin ??= (int) round($min);
                $salaryMax ??= (int) round($max);
            }
        }

        if ($salaryMin !== null && $salaryMax !== null && $salaryMax < $salaryMin) {
            [$salaryMin, $salaryMax] = [$salaryMax, $salaryMin];
        }

        return [$salaryMin, $salaryMax];
    }

    /**
     * Sponsorship is only taken from explicit source data. Never inferred from
     * country, employer name, or title.
     */
    private function normalizeSponsorship(mixed $value): string
    {
        $value = $this->cleanText($value);
        if ($value === null) {
            return 'unknown';
        }

        $key = strtolower($value);

        return match (true) {
            in_array($key, ['supported', 'yes', 'true', 'available', 'visa sponsorship', 'sponsorship available'], true) => 'supported',
            in_array($key, ['unavailable', 'no', 'false', 'none', 'not available', 'no sponsorship', 'not supported'], true) => 'unavailable',
            default => 'unknown',
        };
    }

    private function normalizeDate(mixed $value): ?string
    {
        $value = $this->cleanText($value);
        if ($value === null) {
            return null;
        }

        $timestamp = strtotime($value);

        return $timestamp ? date('Y-m-d', $timestamp) : null;
    }

    private function normalizeDateTime(mixed $value): ?string
    {
        $value = $this->cleanText($value);
        if ($value === null) {
            return null;
        }

        $timestamp = strtotime($value);

        return $timestamp ? date('Y-m-d H:i:s', $timestamp) : null;
    }

    /**
     * Group failures so the source health UI can show why imports fail.
     */
    private function categorize(\Throwable $e): string
    {
        if ($e instanceof ConnectionException) {
            return 'network';
        }
        if ($e instanceof QueryException) {
            return 'database';
        }

        $message = strtolower($e->getMessage());

        return match (true) {
            str_contains($message, 'unsafe or missing') => 'url_safety',
            str_contains($message, 'rate limit') || str_contains($message, '429') => 'rate_limit',
            str_contains($message, 'request failed') => 'http',
            str_contains($message, 'invalid feed') || str_contains($message, 'xml') => 'parse',
            str_contains($message, 'malformed') => 'parse',
            str_contains($message, 'no adapter') => 'adapter',
            str_contains($message, 'missing required') => 'validation',
            default => 'unknown',
        };
    }

    private function bumpCategory(array &$categories, string $category): void
    {
        $categories[$category] = ($categories[$category] ?? 0) + 1;
    }
}
