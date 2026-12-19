<?php

namespace App\Services;

use App\Models\JobSource;

/**
 * Explains why a source can or cannot be connected.
 *
 * Fetches the source URL through the SSRF-safe validation path and classifies
 * the response: anti-bot block, JavaScript-only shell, a page without a job
 * listing, or a usable listing (with a suggested integration method and any
 * discovered RSS feed). Read-only: it never changes lifecycle state, never
 * runs schedules and never stores the fetched body.
 */
class SourceDiagnosticsService
{
    /** Lower-cased body/title markers of anti-bot interstitials. */
    private const CHALLENGE_MARKERS = [
        'just a moment' => 'Cloudflare challenge',
        'cf-challenge' => 'Cloudflare challenge',
        'challenge-platform' => 'Cloudflare challenge',
        'attention required! | cloudflare' => 'Cloudflare block',
        'radware' => 'Radware bot protection',
        'captcha-delivery' => 'DataDome captcha',
        'incapsula' => 'Imperva/Incapsula protection',
        'pardon our interruption' => 'Bot protection',
        'security check' => 'Anti-bot security check',
        'request unsuccessful' => 'Bot protection',
        'access denied' => 'Access denied',
    ];

    private const JOB_LINK_PATTERN = '#(?:/job|/jobs|vacanc|career|position|opening|offer|stellen|praca|stilling|emploi|empleo|oferta|delovno|vacature|arbete|dzobs)#i';

    public function __construct(private SourceValidationService $validation) {}

    /** @return array<string, mixed> */
    public function diagnose(JobSource $source): array
    {
        $url = (string) ($source->canonical_url ?: $source->base_url ?: '');
        if ($url === '') {
            return $this->result($source, $url, 'unreachable', 'This source has no URL.');
        }

        // Follow redirects and honour robots.txt exactly like sync does.
        $checked = $this->validation->validate($url);
        if (! $checked['ok']) {
            $reason = (string) ($checked['reason'] ?? 'unknown');
            if ($reason === 'http_status' && (int) ($checked['http_status'] ?? 0) >= 400) {
                return $this->result(
                    $source,
                    $url,
                    'blocked',
                    'The site refused automated access (HTTP ' . (int) $checked['http_status'] . ').',
                    ['reason' => $reason],
                );
            }
            $detail = match ($reason) {
                'robots_disallowed' => 'robots.txt disallows syncing this path.',
                'body_too_large' => 'The page is larger than the validation limit.',
                default => 'The page could not be fetched: ' . $reason . '.',
            };

            return $this->result($source, $url, 'unreachable', $detail, ['reason' => $reason]);
        }

        $finalUrl = (string) ($checked['final_url'] ?? $url);
        $httpStatus = (int) ($checked['http_status'] ?? 0);
        $body = '';
        $fetched = $this->validation->fetchPinned($finalUrl);
        if ($fetched['ok'] ?? false) {
            $body = (string) $fetched['response']->body();
        }

        $signals = $this->signals($body, $finalUrl);
        $signals['robots_disallowed'] = (bool) ($checked['robots']['disallowed'] ?? false);
        $signals['title'] = (string) ($checked['title'] ?? $signals['title'] ?? '');

        if ($httpStatus >= 400 || ($checked['access_restricted'] ?? false)) {
            return $this->result($source, $url, 'blocked', 'The site refused automated access (HTTP ' . $httpStatus . ').', $signals);
        }

        $lower = mb_strtolower($body);
        foreach (self::CHALLENGE_MARKERS as $marker => $label) {
            if (str_contains($lower, $marker)) {
                return $this->result($source, $url, 'blocked', $label . ' detected; the site blocks automated access.', $signals);
            }
        }

        if ($signals['rss_feeds'] !== []) {
            return $this->result($source, $url, 'ok', 'RSS/Atom feed discovered; use the feed URL for reliable sync.', $signals, 'RSS_XML', $signals['rss_feeds'][0]);
        }

        if ($signals['job_links'] >= 5 && $signals['repeated_job_links'] >= 5) {
            return $this->result($source, $url, 'ok', $signals['job_links'] . ' job links found in the HTML; an approved HTML adapter can extract them.', $signals, 'APPROVED_HTML');
        }

        if ($signals['anchors'] < 15 || $signals['scripts'] >= 15) {
            return $this->result($source, $url, 'js_only', 'The HTML contains almost no content; the site renders its listings with JavaScript (browser worker required).', $signals);
        }

        return $this->result($source, $url, 'no_listing', 'The page loads, but no job listing was found in its HTML (homepage, guidance or search form).', $signals);
    }

    /**
     * @return array{title: string, anchors: int, job_links: int, scripts: int, json_ld: bool, rss_feeds: list<string>}
     */
    private function signals(string $body, string $baseUrl): array
    {
        $title = '';
        if (preg_match('/<title[^>]*>(.*?)<\/title>/is', $body, $match) === 1) {
            $title = trim(html_entity_decode(strip_tags($match[1]), ENT_QUOTES | ENT_HTML5, 'UTF-8'));
        }

        $anchors = preg_match_all('/<a\b[^>]*href=/i', $body);
        $scripts = preg_match_all('/<script\b/i', $body);
        $jobLinks = 0;
        $shapes = [];
        if (preg_match_all('/<a\b[^>]*href=["\']([^"\']+)["\']/i', $body, $matches)) {
            foreach ($matches[1] as $href) {
                $href = (string) $href;
                if (preg_match(self::JOB_LINK_PATTERN, $href) !== 1) {
                    continue;
                }
                $jobLinks++;
                // A real listing repeats one URL template (e.g. /jobs/123,
                // /jobs/456); navigation links are all distinct.
                $shape = preg_replace('/[0-9a-f]{8}-[0-9a-f-]{20,}/i', '*', $href) ?? $href;
                $shape = preg_replace('/\d+/', 'N', $shape) ?? $shape;
                $shapes[$shape] = ($shapes[$shape] ?? 0) + 1;
            }
        }
        $repeated = $shapes === [] ? 0 : max($shapes);

        $feeds = [];
        if (preg_match_all('/<link\b[^>]*>/i', $body, $links)) {
            foreach ($links[0] as $tag) {
                if (preg_match('/type=["\']application\/(?:rss|atom)\+xml["\']/i', $tag) !== 1) {
                    continue;
                }
                if (preg_match('/href=["\']([^"\']+)["\']/i', $tag, $href) === 1) {
                    $feed = $this->absoluteUrl($href[1], $baseUrl);
                    $check = $this->validation->checkUrl($feed);
                    if ($check['ok']) {
                        $feeds[] = $feed;
                    }
                }
            }
        }

        return [
            'title' => $title,
            'anchors' => (int) $anchors,
            'job_links' => $jobLinks,
            'repeated_job_links' => $repeated,
            'scripts' => (int) $scripts,
            'json_ld' => str_contains($body, 'JobPosting'),
            'rss_feeds' => array_values(array_unique($feeds)),
        ];
    }

    private function absoluteUrl(string $url, string $base): string
    {
        if (preg_match('#^https?://#i', $url) === 1) {
            return $url;
        }
        $parts = parse_url($base) ?: [];
        $prefix = (string) ($parts['scheme'] ?? 'https') . '://' . (string) ($parts['host'] ?? '')
            . (isset($parts['port']) ? ':' . $parts['port'] : '');

        return str_starts_with($url, '/') ? $prefix . $url : $prefix . '/' . ltrim($url, '/');
    }

    /**
     * @param array<string, mixed> $signals
     * @return array<string, mixed>
     */
    private function result(
        JobSource $source,
        string $url,
        string $classification,
        string $detail,
        array $signals = [],
        ?string $suggestedMethod = null,
        ?string $suggestedRssUrl = null,
    ): array {
        return [
            'source_id' => $source->id,
            'url' => $url,
            'classification' => $classification,
            'detail' => $detail,
            'suggested_method' => $suggestedMethod,
            'suggested_rss_url' => $suggestedRssUrl,
            'signals' => $signals,
        ];
    }
}
