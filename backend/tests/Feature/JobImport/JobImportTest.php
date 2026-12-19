<?php

namespace Tests\Feature\JobImport;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Queue;
use Tests\TestCase;

class JobImportTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function makeAdmin(): \App\Models\User
    {
        return \App\Models\User::factory()->create(['is_admin' => true]);
    }

    private function login(\App\Models\User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    public function test_admin_can_create_source(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Test RSS',
            'type' => 'rss',
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ], self::SPA_HEADERS)->assertStatus(201);
    }

    public function test_non_admin_cannot_create_source(): void
    {
        $user = \App\Models\User::factory()->create();
        $this->login($user);

        $this->postJson('/api/v1/job-sources', [
            'name' => 'X',
            'type' => 'rss',
        ], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_rss_import_creates_jobs(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'RSS Source',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $rss = '<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title>'
            . '<item><title>Backend Engineer</title><link>https://example.com/jobs/1</link>'
            . '<description>Build APIs.</description><pubDate>Mon, 01 Jan 2024 00:00:00 GMT</pubDate></item>'
            . '</channel></rss>';

        Http::fake([
            'example.com/*' => Http::response($rss, 200, ['Content-Type' => 'application/rss+xml']),
        ]);

        $resp = $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertSame('completed', $resp->json('import.status'));
        $this->assertSame(1, $resp->json('import.imported_count'));
        $this->assertDatabaseHas('job_listings', ['title' => 'Backend Engineer']);
    }

    public function test_rss_import_deduplicates(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'RSS Source',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $rss = '<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title>'
            . '<item><title>Backend Engineer</title><link>https://example.com/jobs/1</link>'
            . '<description>Build APIs.</description></item>'
            . '</channel></rss>';

        Http::fake([
            'example.com/*' => Http::response($rss, 200),
        ]);

        $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)->assertStatus(200);
        $firstCount = \App\Models\JobListing::count();

        // Re-import same feed
        $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($firstCount, \App\Models\JobListing::count());
    }

    public function test_json_import(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'JSON Source',
            'type' => 'json_api',
            'enabled' => true,
            'config' => ['endpoint' => 'https://example.com/api/jobs'],
        ]);

        Http::fake([
            'example.com/*' => Http::response([
                'jobs' => [
                    ['title' => 'Frontend Dev', 'company' => 'ACME', 'description' => 'Build UI.'],
                ],
            ], 200),
        ]);

        $resp = $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertSame(1, $resp->json('import.imported_count'));
        $this->assertDatabaseHas('job_listings', ['title' => 'Frontend Dev']);
    }

    public function test_invalid_feed_returns_failed(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'Bad RSS',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/bad.xml'],
        ]);

        Http::fake([
            'example.com/*' => Http::response('not xml', 200),
        ]);

        $resp = $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertSame('failed', $resp->json('import.status'));
    }

    public function test_disabled_source_cannot_import(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'Disabled',
            'type' => 'rss',
            'enabled' => false,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)
            ->assertStatus(422);
    }

    public function test_import_history(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'S',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        Http::fake([
            'example.com/*' => Http::response('<?xml version="1.0"?><rss version="2.0"><channel><title>F</title></channel></rss>', 200),
        ]);

        $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS)->assertStatus(200);

        $this->getJson("/api/v1/job-sources/{$source->id}/import-history", self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_url_safety_blocks_private(): void
    {
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://127.0.0.1/foo'));
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://localhost/foo'));
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://100.64.0.1/foo'));
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://[::ffff:127.0.0.1]/foo'));
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('http://user:pass@example.com/foo'));
        $this->assertFalse(\App\Services\JobImport\UrlSafety::isSafe('ftp://example.com/foo'));
        $this->assertTrue(\App\Services\JobImport\UrlSafety::isSafe('https://example.com/foo'));
    }

    public function test_queue_import_dispatches_job(): void
    {
        Queue::fake();

        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'Q',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $this->postJson("/api/v1/job-sources/{$source->id}/import/queue", [], self::SPA_HEADERS)
            ->assertStatus(202);

        Queue::assertPushed(\App\Jobs\RunJobSourceImport::class);
    }

    public function test_schedule_config(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $source = \App\Models\JobSource::create([
            'name' => 'S',
            'type' => 'rss',
            'enabled' => true,
        ]);

        $this->patchJson("/api/v1/job-sources/{$source->id}/schedule", [
            'schedule_enabled' => true,
            'schedule_interval_minutes' => 30,
        ], self::SPA_HEADERS)->assertStatus(200)
            ->assertJsonPath('source.schedule_enabled', true);

        $source->refresh();
        $this->assertTrue($source->schedule_enabled);
        $this->assertNotNull($source->next_run_at);
    }
}
