<?php

namespace App\Services;

use App\Models\JobSource;
use App\Models\SourceIntegration;

/** Strict source lifecycle state machine and connection gate. */
class SourceIntegrationManager
{
    private const TRANSITIONS = [
        'DISCOVERED' => ['PENDING_REVIEW'],
        'PENDING_REVIEW' => ['VALIDATING', 'DISABLED'],
        'VALIDATING' => ['VALIDATION_FAILED', 'INTEGRATION_READY'],
        'VALIDATION_FAILED' => ['VALIDATING', 'DISABLED'],
        'INTEGRATION_READY' => ['CONNECTED', 'DISABLED'],
        'CONNECTED' => ['SYNCING', 'DEGRADED', 'DISABLED'],
        'SYNCING' => ['CONNECTED', 'DEGRADED', 'FAILED'],
        'DEGRADED' => ['CONNECTED', 'FAILED', 'DISABLED'],
        'FAILED' => ['VALIDATING', 'DISABLED'],
        'DISABLED' => ['PENDING_REVIEW'],
    ];

    public function transition(JobSource $source, string $to, array $evidence = []): JobSource
    {
        $from = (string) $source->lifecycle_status;
        if (! in_array($to, self::TRANSITIONS[$from] ?? [], true)) {
            throw new \RuntimeException('Invalid source transition: ' . $from . ' -> ' . $to);
        }
        if ($to === 'CONNECTED') {
            foreach (['safe_validation', 'method_selected', 'adapter_valid', 'test_extraction',
                'normalization', 'duplicate_check', 'user_approval'] as $gate) {
                if (empty($evidence[$gate])) {
                    throw new \RuntimeException('Connection gate missing: ' . $gate);
                }
            }
        }
        $source->update(['lifecycle_status' => $to]);

        return $source->fresh();
    }

    /** @param array<string, mixed> $spec */
    public function saveIntegration(JobSource $source, string $method, array $spec, array $credentials = []): SourceIntegration
    {
        $valid = app(SourceAdapterRegistry::class)->validate($method, $spec);
        if (! $valid['ok']) {
            throw new \RuntimeException('Invalid adapter spec: ' . $valid['reason']);
        }

        return SourceIntegration::updateOrCreate(
            ['user_id' => $source->user_id, 'job_source_id' => $source->id],
            ['integration_method' => $method, 'config' => $spec, 'encrypted_credentials' => $credentials ?: null, 'status' => 'DRAFT']
        );
    }
}
