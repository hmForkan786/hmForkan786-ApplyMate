<?php

namespace App\Services;

use App\Models\JobSource;

/**
 * Validation gate for AI-suggested adapter specifications.
 *
 * The specification is declarative only: it is validated against a fixed JSON
 * Schema, checked for unsafe code/URLs/selectors, exercised against a bounded
 * HTML fixture with a deterministic extractor, then normalization-checked.
 * No generated code is ever executed.
 */
class SourceAdapterSpecValidator
{
    public const JSON_SCHEMA = [
        '$schema' => 'https://json-schema.org/draft/2020-12/schema',
        'title' => 'ApplyMateAdapterSpecification',
        'type' => 'object',
        'additionalProperties' => false,
        'required' => ['version', 'integration_method', 'selectors', 'pagination', 'signals'],
        'properties' => [
            'version' => ['type' => 'string', 'pattern' => '/^[0-9]+(\.[0-9]+)*$/'],
            'integration_method' => ['type' => 'string',
                'enum' => ['OFFICIAL_API', 'RSS_XML', 'APPROVED_HTML', 'USER_JOB_URL']],
            'selectors' => [
                'type' => 'object',
                'additionalProperties' => false,
                'required' => ['listing_container', 'job_link', 'title'],
                'properties' => [
                    'listing_container' => ['type' => 'string'],
                    'job_link' => ['type' => 'string'],
                    'title' => ['type' => 'string'],
                    'company' => ['type' => 'string'],
                    'location' => ['type' => 'string'],
                    'description' => ['type' => 'string'],
                    'employment_type' => ['type' => 'string'],
                    'salary' => ['type' => 'string'],
                    'posted_date' => ['type' => 'string'],
                    'closing_date' => ['type' => 'string'],
                    'apply_url' => ['type' => 'string'],
                ],
            ],
            'pagination' => [
                'type' => 'object',
                'additionalProperties' => false,
                'properties' => [
                    'pattern' => ['type' => 'string'],
                    'next_selector' => ['type' => 'string'],
                ],
            ],
            'signals' => [
                'type' => 'object',
                'additionalProperties' => false,
                'properties' => [
                    'json_ld' => ['type' => 'boolean'],
                    'rss_hint' => ['type' => 'string'],
                    'api_hint' => ['type' => 'string'],
                ],
            ],
        ],
    ];

    private const FORBIDDEN_CODE = '/\b(eval|exec|system|passthru|shell_exec|proc_open|popen|assert|include|require|function|class|__halt_compiler)\s*\(/i';

    private const FORBIDDEN_URL = '/(javascript|data|file|ftp|gopher|php):/i';

    public function __construct(
        private SourceValidationService $validation,
        private SourceNormalizationService $normalization,
    ) {}

    /** @return array<string, mixed> */
    public function validate(array $spec, string $fixtureHtml = '', ?JobSource $source = null): array
    {
        $schema = $this->validateSchema($spec);
        if (! $schema['ok']) {
            return $schema;
        }
        $security = $this->validateSecurity($spec);
        if (! $security['ok']) {
            return $security;
        }

        $urls = [];
        foreach (['pagination.pattern', 'signals.rss_hint', 'signals.api_hint'] as $path) {
            $value = $this->get($spec, $path);
            if (! is_string($value) || $value === '') {
                continue;
            }
            $candidate = str_replace(['{page}', '{cursor}'], '1', $value);
            if (preg_match('#^https?://#i', $candidate) !== 1) {
                return $this->fail('unsafe_url', 'URL field must be an absolute http(s) URL: ' . $path);
            }
            $checked = $this->validation->checkUrl($candidate);
            if (! $checked['ok']) {
                return $this->fail('unsafe_url', 'URL field rejected by SSRF validation: ' . $path);
            }
            $urls[] = $path;
        }

        if ($fixtureHtml !== '') {
            $fixture = $this->fixtureTest($spec, $fixtureHtml, $source);
            if (! $fixture['ok']) {
                return $fixture;
            }
        } else {
            return $this->fail('fixture_required', 'A bounded HTML fixture is required before approval.');
        }

        return [
            'ok' => true,
            'schema_version' => '2020-12-subset',
            'checked_urls' => $urls,
            'fixture' => $fixture,
        ];
    }

    /** @return array<string, mixed> */
    public function validateSchema(mixed $value, ?array $schema = null, string $path = '$'): array
    {
        $schema ??= self::JSON_SCHEMA;
        $type = $schema['type'] ?? null;
        $actual = match ($type) {
            'object' => is_array($value) && ! array_is_list($value),
            'array' => is_array($value) && array_is_list($value),
            'string' => is_string($value),
            'boolean' => is_bool($value),
            'number' => is_int($value) || is_float($value),
            'integer' => is_int($value),
            default => true,
        };
        if (! $actual) {
            return $this->fail('schema_type', 'Expected ' . $type . ' at ' . $path);
        }
        if (isset($schema['enum']) && ! in_array($value, $schema['enum'], true)) {
            return $this->fail('schema_enum', 'Value not allowed at ' . $path);
        }
        if (isset($schema['pattern']) && (is_string($value)) && preg_match($schema['pattern'], $value) !== 1) {
            return $this->fail('schema_pattern', 'Invalid format at ' . $path);
        }
        if (is_array($value) && ! array_is_list($value)) {
            foreach ($schema['required'] ?? [] as $required) {
                if (! array_key_exists($required, $value)) {
                    return $this->fail('schema_required', 'Missing required field at ' . $path . '.' . $required);
                }
            }
            if (($schema['additionalProperties'] ?? true) === false) {
                foreach (array_keys($value) as $key) {
                    if (! isset($schema['properties'][$key])) {
                        return $this->fail('schema_additional', 'Unexpected field at ' . $path . '.' . $key);
                    }
                }
            }
            foreach ($value as $key => $child) {
                if (isset($schema['properties'][$key])) {
                    $result = $this->validateSchema($child, $schema['properties'][$key], $path . '.' . $key);
                    if (! $result['ok']) {
                        return $result;
                    }
                }
            }
        }

        return ['ok' => true];
    }

    /** @return array<string, mixed> */
    public function validateSecurity(array $spec): array
    {
        $json = json_encode($spec);
        if ($json === false || preg_match(self::FORBIDDEN_CODE, $json) === 1
            || str_contains($json, '<?php') || str_contains($json, '<script')) {
            return $this->fail('unsafe_spec', 'Specification contains executable code markers.');
        }
        if (preg_match(self::FORBIDDEN_URL, $json) === 1) {
            return $this->fail('unsafe_url_scheme', 'Specification contains a forbidden URL scheme.');
        }
        foreach ($spec['selectors'] ?? [] as $key => $value) {
            if (! is_string($value) || mb_strlen($value) > 240) {
                return $this->fail('invalid_selector', 'Selector too long or not a string: selectors.' . $key);
            }
            if (preg_match('/^[\w\s\#\.\-\[\]\=\"\'\>\,\:\(\)\*\+\~\^\$]+$/u', $value) !== 1) {
                return $this->fail('invalid_selector', 'Selector contains disallowed characters: selectors.' . $key);
            }
            if (stripos($value, 'expression') !== false || stripos($value, 'url(') !== false) {
                return $this->fail('invalid_selector', 'Selector uses a dynamic expression: selectors.' . $key);
            }
        }
        if (isset($spec['pagination']['next_selector'])) {
            $next = $spec['pagination']['next_selector'];
            if (! is_string($next) || mb_strlen($next) > 240
                || preg_match('/^[\w\s\#\.\-\[\]\=\"\'\>\,\:\(\)\*\+\~\^\$]+$/u', $next) !== 1) {
                return $this->fail('invalid_selector', 'Invalid next_selector.');
            }
        }

        return ['ok' => true];
    }

    /** @return array<string, mixed> */
    public function fixtureTest(array $spec, string $html, ?JobSource $source = null): array
    {
        if (mb_strlen($html) > 262144) {
            return $this->fail('fixture_too_large', 'Fixture exceeds 256 KB limit.');
        }
        if (preg_match('/<!DOCTYPE[^>]*\[/i', $html) === 1) {
            return $this->fail('fixture_dtd', 'Fixture contains a DTD/entity declaration.');
        }
        $dom = new \DOMDocument();
        $previous = libxml_use_internal_errors(true);
        $loaded = $dom->loadHTML('<?xml encoding="UTF-8"?>' . $html, LIBXML_NONET);
        libxml_clear_errors();
        libxml_use_internal_errors($previous);
        if (! $loaded) {
            return $this->fail('fixture_invalid_html', 'Fixture HTML could not be parsed.');
        }
        $xpath = new \DOMXPath($dom);

        $links = [];
        foreach ($this->nodes($xpath, (string) ($spec['selectors']['job_link'] ?? '')) as $node) {
            if ($node instanceof \DOMElement && $node->hasAttribute('href')) {
                $links[] = $node->getAttribute('href');
            }
        }
        if ($links === []) {
            return $this->fail('fixture_no_job_links', 'Fixture yielded no job links.');
        }

        // Evaluate fields inside the first job card so a multi-card fixture
        // reports that card's own title/company instead of the page-wide first match.
        $firstLink = null;
        foreach ($this->nodes($xpath, (string) ($spec['selectors']['job_link'] ?? '')) as $node) {
            if ($node instanceof \DOMElement) {
                $firstLink = $node;
                break;
            }
        }
        $root = $firstLink !== null ? $this->cardRoot($firstLink) : null;

        $sampleUrl = $this->absoluteUrl((string) $links[0], (string) ($spec['pagination']['pattern'] ?? 'https://example.com'));
        $check = $this->validation->checkUrl($sampleUrl);
        if (! $check['ok']) {
            return $this->fail('fixture_unsafe_url', 'Extracted job URL failed safety validation.');
        }

        $item = [
            'title' => $this->text($xpath, (string) ($spec['selectors']['title'] ?? ''), $root),
            'company_name' => $this->text($xpath, (string) ($spec['selectors']['company'] ?? ''), $root),
            'location' => $this->text($xpath, (string) ($spec['selectors']['location'] ?? ''), $root),
            'description' => $this->text($xpath, (string) ($spec['selectors']['description'] ?? ''), $root),
            'employment_type' => $this->text($xpath, (string) ($spec['selectors']['employment_type'] ?? ''), $root),
            'salary' => $this->text($xpath, (string) ($spec['selectors']['salary'] ?? ''), $root),
            'source_url' => $sampleUrl,
        ];
        $normalized = $this->normalization->normalize($item, $source);
        $decision = $this->normalization->check($normalized);

        return [
            'ok' => true,
            'sample' => $item,
            'normalized' => $normalized,
            'dedup_decision' => $decision['status'] ?? 'unique',
            'links_extracted' => count($links),
        ];
    }

    public const MAX_EXTRACT_CHARS = 2097152;

    /**
     * Extract a bounded sample with an already validated/approved spec.
     *
     * The live-extraction bound is larger than the fixture bound (256 KB)
     * because browser-rendered listing pages are often bigger; fixtures stay
     * strictly smaller at approval time.
     *
     * @return list<array<string, string>>
     */
    public function extractItems(array $spec, string $html): array
    {
        if (mb_strlen($html) > self::MAX_EXTRACT_CHARS || preg_match('/<!DOCTYPE[^>]*\[/i', $html) === 1) {
            return [];
        }
        $dom = new \DOMDocument();
        $previous = libxml_use_internal_errors(true);
        $loaded = $dom->loadHTML('<?xml encoding="UTF-8"?>' . $html, LIBXML_NONET);
        libxml_clear_errors();
        libxml_use_internal_errors($previous);
        if (! $loaded) {
            return [];
        }
        $xpath = new \DOMXPath($dom);
        $items = [];
        $base = (string) ($spec['pagination']['pattern'] ?? 'https://example.com');
        foreach ($this->nodes($xpath, (string) ($spec['selectors']['job_link'] ?? '')) as $node) {
            if (! $node instanceof \DOMElement || ! $node->hasAttribute('href')) {
                continue;
            }
            $url = $this->absoluteUrl($node->getAttribute('href'), $base);
            if (! $this->validation->checkUrl($url)['ok']) {
                continue;
            }
            $root = $this->cardRoot($node);
            $items[] = [
                'title' => $this->text($xpath, (string) ($spec['selectors']['title'] ?? ''), $root),
                'company_name' => $this->text($xpath, (string) ($spec['selectors']['company'] ?? ''), $root),
                'location' => $this->text($xpath, (string) ($spec['selectors']['location'] ?? ''), $root),
                'description' => $this->text($xpath, (string) ($spec['selectors']['description'] ?? ''), $root),
                'employment_type' => $this->text($xpath, (string) ($spec['selectors']['employment_type'] ?? ''), $root),
                'salary' => $this->text($xpath, (string) ($spec['selectors']['salary'] ?? ''), $root),
                'source_url' => $url,
            ];
            if (count($items) >= 10) {
                break;
            }
        }

        return $items;
    }

    /**
     * Nearest card-like ancestor of a job link. Field selectors are evaluated
     * inside it so every listing gets its own title/company instead of the
     * first match on the page. Returns null when no card boundary is found,
     * in which case field lookups stay document-wide (previous behavior).
     */
    private function cardRoot(\DOMNode $node): ?\DOMNode
    {
        $candidate = $node;
        $depth = 0;
        while ($candidate instanceof \DOMElement && $depth < 12) {
            $tag = strtolower($candidate->tagName);
            $class = strtolower($candidate->getAttribute('class'));
            if (in_array($tag, ['article', 'li', 'tr', 'section'], true)
                || preg_match('/(card|item|result|row|listing|offer|vacanc|stellenangebot)/', $class) === 1) {
                return $candidate;
            }
            $candidate = $candidate->parentNode;
            $depth++;
        }

        return null;
    }

    /** @return list<\DOMNode> */
    private function nodes(\DOMXPath $xpath, string $selector, ?\DOMNode $context = null): array
    {
        if ($selector === '') {
            return [];
        }
        $expression = $this->selectorToXPath($selector);
        if ($context !== null) {
            $expression = './/' . ltrim(substr($expression, 2), '/');
        }
        $result = [];
        $nodeList = @$xpath->query($expression, $context);
        if ($nodeList !== false) {
            foreach ($nodeList as $node) {
                $result[] = $node;
            }
        }

        return $result;
    }

    private function text(\DOMXPath $xpath, string $selector, ?\DOMNode $context = null): string
    {
        foreach ($this->nodes($xpath, $selector, $context) as $node) {
            $text = trim(preg_replace('/\s+/', ' ', $node->textContent) ?? '');
            if ($text !== '') {
                return mb_substr($text, 0, 2000);
            }
        }

        return '';
    }

    /** Translate a small, safe CSS subset into XPath (no code evaluation). */
    private function selectorToXPath(string $selector): string
    {
        $parts = preg_split('/\s+/', trim($selector)) ?: [];
        $xpath = '';
        foreach ($parts as $part) {
            if (! preg_match('/^([a-zA-Z][\w-]*|\*)?((?:[#.][\w-]+|\[[^\]]+\])*)$/', $part, $matches)) {
                return '//none';
            }
            $tag = $matches[1] !== '' ? $matches[1] : '*';
            $modifiers = $matches[2];
            $conditions = [];
            preg_match_all('/([#.])([\w-]+)|\[([\w-]+)(?:([*^$]?)=["\']([^"\']*)["\'])?\]/', $modifiers, $found, PREG_SET_ORDER);
            foreach ($found as $token) {
                if (($token[1] ?? '') === '#') {
                    $conditions[] = '@id=' . $this->quote($token[2]);
                } elseif (($token[1] ?? '') === '.') {
                    $conditions[] = 'contains(concat(" ", normalize-space(@class), " "), " ' . $token[2] . ' ")';
                } else {
                    $attribute = $token[3];
                    $operator = $token[4] ?? '';
                    $value = $token[5] ?? '';
                    $conditions[] = match ($operator) {
                        '*' => 'contains(@' . $attribute . ', ' . $this->quote($value) . ')',
                        '^' => 'starts-with(@' . $attribute . ', ' . $this->quote($value) . ')',
                        '$' => 'substring(@' . $attribute . ', string-length(@' . $attribute . ') - '
                            . (mb_strlen($value) - 1) . ')=' . $this->quote($value),
                        default => $value !== '' ? '@' . $attribute . '=' . $this->quote($value) : '@' . $attribute,
                    };
                }
            }
            $xpath .= '//' . $tag . ($conditions !== [] ? '[' . implode(' and ', $conditions) . ']' : '');
        }

        return $xpath !== '' ? $xpath : '//none';
    }

    private function quote(string $value): string
    {
        return "'" . str_replace("'", "\\'", $value) . "'";
    }

    private function absoluteUrl(string $url, string $base): string
    {
        if (preg_match('#^https?://#i', $url) === 1) {
            return $url;
        }
        $parts = parse_url($base) ?: [];
        $prefix = (string) ($parts['scheme'] ?? 'https') . '://' . (string) ($parts['host'] ?? 'example.com');

        return str_starts_with($url, '/') ? $prefix . $url : $prefix . '/' . ltrim($url, '/');
    }

    /** @return array<string, mixed> */
    private function get(array $data, string $path): mixed
    {
        $value = $data;
        foreach (explode('.', $path) as $key) {
            if (! is_array($value) || ! array_key_exists($key, $value)) {
                return null;
            }
            $value = $value[$key];
        }

        return $value;
    }

    /** @return array<string, mixed> */
    private function fail(string $reason, string $message): array
    {
        return ['ok' => false, 'reason' => $reason, 'message' => $message];
    }
}
