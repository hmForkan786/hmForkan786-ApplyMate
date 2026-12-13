<?php

namespace App\Services\JobImport;

/** Maps adapter-specific raw listings into the unified ApplyMate job schema. */
class JobNormalizationService
{
    /** @param array<string, mixed> $raw @return array<string, mixed> */
    public function normalize(array $raw): array
    {
        $text = fn ($key) => trim((string) ($raw[$key] ?? ''));

        $required = $this->stringList($raw['required_skills'] ?? $raw['requirements'] ?? []);
        $preferred = $this->stringList($raw['preferred_skills'] ?? []);

        return [
            'title' => $text('title'),
            'company_name' => $text('company') ?: $text('company_name'),
            'company_website' => $text('company_website'),
            'location' => $text('location'),
            'country' => $text('country'),
            'remote_type' => $this->remoteType($text('remote_type') ?: $text('work_mode')),
            'employment_type' => $text('employment_type') ?: null,
            'salary_min' => $this->nullableInt($raw['salary_min'] ?? null),
            'salary_max' => $this->nullableInt($raw['salary_max'] ?? null),
            'salary_currency' => $text('salary_currency') ?: null,
            'salary_period' => $text('salary_period') ?: null,
            'description' => $text('description'),
            'requirements' => $text('requirements'),
            'required_skills' => $required,
            'preferred_skills' => $preferred,
            'application_deadline' => $text('application_deadline') ?: null,
            'source_url' => $text('source_url') ?: $text('url'),
            'external_id' => $text('external_id') ?: null,
            'posted_at' => $text('posted_at') ?: null,
        ];
    }

    /** @return list<string> */
    private function stringList(mixed $value): array
    {
        if (is_string($value)) {
            $value = preg_split('/[,;\n]/', $value) ?: [];
        }
        if (! is_array($value)) {
            return [];
        }

        return array_values(array_unique(array_filter(array_map(
            fn ($item) => mb_substr(trim((string) $item), 0, 80),
            $value
        ))));
    }

    private function remoteType(string $value): ?string
    {
        $value = strtolower(str_replace([' ', '-'], '_', $value));

        return match ($value) {
            'remote' => 'remote',
            'hybrid' => 'hybrid',
            'on_site', 'onsite', 'office' => 'on_site',
            default => null,
        };
    }

    private function nullableInt(mixed $value): ?int
    {
        return is_numeric($value) ? (int) $value : null;
    }
}
