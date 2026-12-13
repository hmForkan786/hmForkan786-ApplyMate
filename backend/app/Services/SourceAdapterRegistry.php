<?php

namespace App\Services;

/** Explicitly approved integration methods. No dynamic code or eval is ever allowed. */
class SourceAdapterRegistry
{
    public const METHODS = ['OFFICIAL_API', 'RSS_XML', 'APPROVED_HTML', 'USER_JOB_URL', 'NONE'];

    /** @param array<string, mixed> $spec */
    public function validate(string $method, array $spec): array
    {
        if (! in_array($method, self::METHODS, true)) {
            return ['ok' => false, 'reason' => 'unsupported_method'];
        }
        if ($method === 'NONE') {
            return ['ok' => false, 'reason' => 'no_integration_method'];
        }
        $required = match ($method) {
            'OFFICIAL_API' => ['base_url', 'json_mapping'],
            'RSS_XML' => ['feed_url'],
            'APPROVED_HTML' => ['listing_url', 'selectors'],
            'USER_JOB_URL' => ['job_url'],
        };
        foreach ($required as $key) {
            if (empty($spec[$key])) {
                return ['ok' => false, 'reason' => 'missing_spec_field:' . $key];
            }
        }
        $json = json_encode($spec);
        if ($json === false || preg_match('/\b(eval|exec|system|passthru|shell_exec|proc_open)\s*\(/i', $json) === 1) {
            return ['ok' => false, 'reason' => 'unsafe_spec'];
        }

        return ['ok' => true, 'method' => $method];
    }
}
