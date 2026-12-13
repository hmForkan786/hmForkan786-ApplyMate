<?php

namespace App\Services;

use App\Models\JobListing;

/** Detects and flags duplicate job postings using normalized hashes and content similarity. */
class JobDeduplicationService
{
    private const SIMILARITY_THRESHOLD = 0.85;

    public function contentHash(array $normalized): string
    {
        $canonical = implode('|', [
            mb_strtolower(trim((string) ($normalized['company_name'] ?? ''))),
            mb_strtolower(trim((string) ($normalized['title'] ?? ''))),
            mb_strtolower(trim((string) ($normalized['location'] ?? ''))),
            mb_strtolower(preg_replace('/\s+/', ' ', trim((string) ($normalized['description'] ?? ''))) ?? ''),
        ]);

        return hash('sha256', $canonical);
    }

    /** @return array<string, mixed> */
    public function classify(array $normalized, ?JobListing $exclude = null): array
    {
        $hash = $this->contentHash($normalized);
        $candidate = JobListing::query()
            ->when($exclude, fn ($q) => $q->where('id', '!=', $exclude->id))
            ->where('content_hash', $hash)
            ->first();
        if ($candidate !== null) {
            return ['status' => 'duplicate', 'duplicate_of_id' => $candidate->id, 'score' => 1.0, 'hash' => $hash];
        }

        $tokens = $this->tokens((string) ($normalized['description'] ?? ''));
        $best = null;
        $bestScore = 0.0;
        foreach (JobListing::query()
            ->when($exclude, fn ($q) => $q->where('id', '!=', $exclude->id))
            ->where('company_name', $normalized['company_name'] ?? '')
            ->where('title', $normalized['title'] ?? '')
            ->limit(100)->get() as $job) {
            $score = $this->similarity($tokens, $this->tokens((string) $job->description));
            if ($score > $bestScore) {
                $best = $job;
                $bestScore = $score;
            }
        }

        if ($best !== null && $bestScore >= self::SIMILARITY_THRESHOLD) {
            return [
                'status' => 'duplicate',
                'duplicate_of_id' => $best->id,
                'score' => round($bestScore, 4),
                'hash' => $hash,
            ];
        }

        return ['status' => 'unique', 'duplicate_of_id' => null, 'score' => round($bestScore, 4), 'hash' => $hash];
    }

    /** @return list<string> */
    private function tokens(string $text): array
    {
        $words = preg_split('/[^a-z0-9]+/', mb_strtolower($text)) ?: [];

        return array_values(array_unique(array_filter($words, fn ($w) => strlen($w) > 2)));
    }

    /** @param list<string> $a @param list<string> $b */
    private function similarity(array $a, array $b): float
    {
        if ($a === [] || $b === []) {
            return 0.0;
        }
        $intersection = count(array_intersect($a, $b));
        $union = count(array_unique(array_merge($a, $b)));

        return $union > 0 ? $intersection / $union : 0.0;
    }
}
