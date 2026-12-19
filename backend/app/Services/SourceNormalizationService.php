<?php

namespace App\Services;

use App\Models\JobListing;
use App\Services\JobImport\JobNormalizationService;

/** Maps adapter items into the canonical job schema with provenance-safe hashes. */
class SourceNormalizationService
{
    public function __construct(
        private JobNormalizationService $normalizer,
        private JobDeduplicationService $dedup,
    ) {}

    /** @param array<string, mixed> $item @return array<string, mixed> */
    public function normalize(array $item, ?\App\Models\JobSource $source = null): array
    {
        $normalized = $this->normalizer->normalize($item);
        if ($source !== null) {
            $normalized['job_source_id'] = $source->id;
            // Listing pages often omit the employer on each card. Attribute
            // such items to the source site instead of leaving company empty,
            // which the required-field gate would otherwise reject.
            if (trim((string) ($normalized['company_name'] ?? '')) === '') {
                $normalized['company_name'] = (string) (parse_url((string) ($source->canonical_url ?? ''), PHP_URL_HOST) ?: '');
            }
        }
        $normalized['content_hash'] = $this->dedup->contentHash($normalized);

        return $normalized;
    }

    /** @param array<string, mixed> $normalized @return array<string, mixed> */
    public function check(array $normalized): array
    {
        if (empty($normalized['title']) || empty($normalized['company_name']) || empty($normalized['description'])) {
            return ['ok' => false, 'reason' => 'missing_required_fields'];
        }

        return $this->dedup->classify($normalized);
    }
}
