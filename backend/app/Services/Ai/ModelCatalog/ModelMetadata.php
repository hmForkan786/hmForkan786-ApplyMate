<?php

namespace App\Services\Ai\ModelCatalog;

/** Normalized, non-secret model catalog metadata. */
class ModelMetadata
{
    public const AVAILABLE = 'AVAILABLE';
    public const UNAVAILABLE = 'UNAVAILABLE';
    public const DEPRECATED = 'DEPRECATED';
    public const UNKNOWN = 'UNKNOWN';

    public const FREE = 'FREE';
    public const PAID = 'PAID';
    public const UNKNOWN_PRICING = 'UNKNOWN';

    /** @param array<string, mixed> $data */
    public function __construct(
        public readonly string $id,
        public readonly string $canonicalSlug,
        public readonly string $name,
        public readonly string $availability,
        public readonly string $pricing,
        public readonly ?float $promptPrice,
        public readonly ?float $completionPrice,
        public readonly ?int $contextLength,
        public readonly ?int $maxCompletionTokens,
        /** @var list<string> */
        public readonly array $supportedParameters,
        /** @var list<string> */
        public readonly array $modalities,
        /** @var list<string> */
        public readonly array $endpoints,
        public readonly ?string $checkedAt,
        public readonly ?string $expirationDate = null,
        /** True when served from cache after a failed live refresh. */
        public bool $stale = false,
    ) {}

    /** @param array<string, mixed> $data */
    public static function fromArray(array $data): self
    {
        $id = (string) ($data['id'] ?? '');
        $expiration = $data['expiration_date'] ?? null;
        $endpoints = is_array($data['endpoints'] ?? null) ? array_values(array_map('strval', $data['endpoints'])) : [];
        $top = is_array($data['top_provider'] ?? null) ? $data['top_provider'] : [];
        $architecture = is_array($data['architecture'] ?? null) ? $data['architecture'] : [];
        $pricing = is_array($data['pricing'] ?? null) ? $data['pricing'] : [];

        $availability = self::UNKNOWN;
        if ($id !== '') {
            if (is_string($expiration) && strtotime($expiration) !== false && strtotime($expiration) < time()) {
                $availability = self::DEPRECATED;
            } elseif ($endpoints === []) {
                $availability = self::UNAVAILABLE;
            } else {
                $availability = self::AVAILABLE;
            }
        }

        $prompt = self::numericPrice($pricing['prompt'] ?? null);
        $completion = self::numericPrice($pricing['completion'] ?? null);
        $classification = self::UNKNOWN_PRICING;
        if ($prompt !== null && $completion !== null) {
            if ($prompt === 0.0 && $completion === 0.0) {
                $classification = self::FREE;
            } elseif ($prompt > 0 && $completion >= 0) {
                $classification = self::PAID;
            }
        }

        $supported = is_array($data['supported_parameters'] ?? null)
            ? array_values(array_map('strval', $data['supported_parameters']))
            : [];
        $modalities = [];
        if (isset($architecture['input_modalities']) && is_array($architecture['input_modalities'])) {
            $modalities = array_values(array_map('strval', $architecture['input_modalities']));
        }
        if (isset($architecture['output_modalities']) && is_array($architecture['output_modalities'])) {
            $modalities = array_values(array_unique(array_merge(
                $modalities,
                array_map('strval', $architecture['output_modalities']),
            )));
        }

        return new self(
            id: $id,
            canonicalSlug: (string) ($data['canonical_slug'] ?? $id),
            name: (string) ($data['name'] ?? $id),
            availability: $availability,
            pricing: $classification,
            promptPrice: $prompt,
            completionPrice: $completion,
            contextLength: isset($data['context_length']) ? (int) $data['context_length'] : null,
            maxCompletionTokens: isset($top['max_completion_tokens']) ? (int) $top['max_completion_tokens'] : null,
            supportedParameters: $supported,
            modalities: $modalities,
            endpoints: $endpoints,
            checkedAt: now()->toIso8601String(),
            expirationDate: is_string($expiration) ? $expiration : null,
        );
    }

    private static function numericPrice(mixed $value): ?float
    {
        if (! is_string($value) && ! is_int($value) && ! is_float($value)) {
            return null;
        }
        $price = (float) $value;
        // -1 is OpenRouter's dynamic-router sentinel, not a known price.
        if ($price < 0) {
            return null;
        }

        return $price;
    }

    /** @return array<string, mixed> */
    public function toArray(): array
    {
        return [
            'id' => $this->id,
            'canonical_slug' => $this->canonicalSlug,
            'name' => $this->name,
            'expiration_date' => $this->expirationDate,
            'availability' => $this->availability,
            'pricing' => $this->pricing,
            'prompt_price' => $this->promptPrice,
            'completion_price' => $this->completionPrice,
            'context_length' => $this->contextLength,
            'max_completion_tokens' => $this->maxCompletionTokens,
            'supported_parameters' => $this->supportedParameters,
            'modalities' => $this->modalities,
            'endpoints' => $this->endpoints,
            'checked_at' => $this->checkedAt,
        ];
    }
}
