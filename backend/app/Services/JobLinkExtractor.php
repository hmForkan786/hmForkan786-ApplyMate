<?php

namespace App\Services;

/**
 * Extracts job details from a listing link: schema.org JobPosting JSON-LD
 * first, then OpenGraph, then plain HTML heuristics. The page is fetched by
 * SourceValidationService, which enforces scheme, host and DNS SSRF checks.
 */
class JobLinkExtractor
{
    private const MAX_DESCRIPTION = 8000;

    public function __construct(private SourceValidationService $validation) {}

    /** @return array<string, mixed> */
    public function extract(string $url): array
    {
        $page = $this->validation->fetchHtml($url);
        if (! ($page['ok'] ?? false)) {
            return [
                'ok' => false,
                'reason' => (string) ($page['reason'] ?? 'fetch_failed'),
                'message' => (string) ($page['message'] ?? 'Could not open the job link.'),
            ];
        }

        $html = (string) $page['html'];
        $finalUrl = (string) $page['final_url'];

        $jsonLd = $this->fromJsonLd($html);
        $openGraph = $this->fromOpenGraph($html);
        $basic = $this->fromHtml($html, $finalUrl);

        $pick = static fn (string $key): ?string => $jsonLd[$key] ?? $openGraph[$key] ?? $basic[$key] ?? null;

        $methods = [];
        if ($jsonLd !== []) {
            $methods[] = 'json-ld';
        }
        if ($openGraph !== []) {
            $methods[] = 'opengraph';
        }
        if ($jsonLd === [] && $openGraph === []) {
            $methods[] = 'html';
        }

        return [
            'ok' => true,
            'source_url' => $finalUrl,
            'title' => $pick('title'),
            'company_name' => $pick('company'),
            'location' => $pick('location'),
            'description' => $pick('description'),
            'method' => implode('+', $methods),
        ];
    }

    /** @return array<string, string> */
    private function fromJsonLd(string $html): array
    {
        if (preg_match_all('#<script[^>]+type=["\']application/ld\+json["\'][^>]*>(.*?)</script>#is', $html, $matches) === false) {
            return [];
        }

        foreach ($matches[1] as $raw) {
            $decoded = html_entity_decode(trim($raw), ENT_QUOTES | ENT_HTML5, 'UTF-8');
            $data = json_decode($decoded, true);
            if (! is_array($data)) {
                continue;
            }
            $posting = $this->findJobPosting($data);
            if ($posting === null) {
                continue;
            }

            $location = null;
            $jobLocation = $posting['jobLocation'] ?? null;
            if (is_array($jobLocation)) {
                $jobLocation = $jobLocation[0] ?? $jobLocation;
                if (is_array($jobLocation)) {
                    $address = $jobLocation['address'] ?? null;
                    if (is_string($address)) {
                        $location = $address;
                    } elseif (is_array($address)) {
                        $location = $this->joinNonEmpty([
                            $address['addressLocality'] ?? null,
                            $address['addressRegion'] ?? null,
                            $address['addressCountry'] ?? null,
                        ]);
                    }
                    $location ??= $jobLocation['name'] ?? null;
                }
            } elseif (is_string($jobLocation)) {
                $location = $jobLocation;
            }

            $result = array_filter([
                'title' => $this->cleanText((string) ($posting['title'] ?? $posting['name'] ?? '')),
                'company' => $this->cleanText((string) ($posting['hiringOrganization']['name'] ?? '')),
                'location' => $this->cleanText((string) ($location ?? '')),
                'description' => $this->cleanText((string) ($posting['description'] ?? ''), self::MAX_DESCRIPTION),
            ], static fn (?string $value): bool => $value !== null && $value !== '');

            if ($result !== []) {
                return $result;
            }
        }

        return [];
    }

    /** @param array<mixed> $data */
    private function findJobPosting(array $data): ?array
    {
        $type = $data['@type'] ?? null;
        $types = is_array($type) ? $type : [$type];
        if (in_array('JobPosting', $types, true)) {
            return $data;
        }
        foreach ($data as $value) {
            if (is_array($value)) {
                $found = $this->findJobPosting($value);
                if ($found !== null) {
                    return $found;
                }
            }
        }

        return null;
    }

    /** @return array<string, string> */
    private function fromOpenGraph(string $html): array
    {
        return array_filter([
            'title' => $this->metaTag($html, 'og:title'),
            'company' => $this->metaTag($html, 'og:site_name'),
            'description' => $this->metaTag($html, 'og:description'),
        ], static fn (?string $value): bool => $value !== null && $value !== '');
    }

    /** @return array<string, string> */
    private function fromHtml(string $html, string $finalUrl): array
    {
        $title = null;
        if (preg_match('/<title[^>]*>(.*?)<\/title>/is', $html, $match) === 1) {
            $title = $this->cleanText($match[1]);
        }
        if ($title === null && preg_match('/<h1[^>]*>(.*?)<\/h1>/is', $html, $match) === 1) {
            $title = $this->cleanText($match[1]);
        }

        $host = strtolower((string) (parse_url($finalUrl, PHP_URL_HOST) ?: ''));
        $company = $host !== '' ? preg_replace('/^www\./', '', $host) : null;

        return array_filter([
            'title' => $title,
            'company' => $company,
            'description' => $this->metaTag($html, 'description'),
        ], static fn (?string $value): bool => $value !== null && $value !== '');
    }

    private function metaTag(string $html, string $name): ?string
    {
        $quoted = preg_quote($name, '#');
        if (preg_match('#<meta[^>]+(?:property|name)=["\']' . $quoted . '["\'][^>]*content=["\'](.*?)["\']#is', $html, $match) === 1
            || preg_match('#<meta[^>]+content=["\'](.*?)["\'][^>]*(?:property|name)=["\']' . $quoted . '["\']#is', $html, $match) === 1) {
            return $this->cleanText($match[1]);
        }

        return null;
    }

    /** @param array<int, mixed> $parts */
    private function joinNonEmpty(array $parts): ?string
    {
        $kept = array_filter(array_map(static fn ($part): string => trim((string) $part), $parts));

        return $kept === [] ? null : implode(', ', $kept);
    }

    private function cleanText(string $value, int $limit = 255): ?string
    {
        $text = html_entity_decode(strip_tags($value), ENT_QUOTES | ENT_HTML5, 'UTF-8');
        $text = str_replace("\u{00A0}", ' ', $text);
        $text = trim((string) preg_replace('/\s+/u', ' ', $text));
        if ($text === '') {
            return null;
        }

        return mb_substr($text, 0, $limit);
    }
}
