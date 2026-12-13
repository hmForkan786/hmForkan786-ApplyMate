<?php

namespace Tests\Feature\EmailMonitoring;

use App\Models\Application;
use App\Models\EmailAccountConnection;
use App\Models\EmailMessage;
use App\Models\JobListing;
use App\Models\User;
use App\Services\Email\Contracts\GmailApiClient;
use App\Services\Email\Contracts\GmailApiClientFactory;
use App\Services\Email\EmailClassificationService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Gmail integration is tested without real credentials using a fake, read-only
 * Gmail client and synthetic message metadata. No real mailbox data is used.
 */
class EmailMonitoringTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    protected function setUp(): void
    {
        parent::setUp();
        config()->set('services.gmail.client_id', 'test-client-id');
        config()->set('services.gmail.client_secret', 'test-client-secret');
        config()->set('services.gmail.redirect_uri', 'http://127.0.0.1/callback');
    }

    private function login(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function connect(User $user): EmailAccountConnection
    {
        return EmailAccountConnection::create([
            'user_id' => $user->id,
            'provider' => 'gmail',
            'email_address' => 'synthetic@example.test',
            'status' => 'connected',
            'tokens' => ['access_token' => 'synthetic-access', 'refresh_token' => 'synthetic-refresh'],
            'scope' => 'https://www.googleapis.com/auth/gmail.readonly',
            'token_expires_at' => now()->addHour(),
        ]);
    }

    public function test_endpoints_require_authentication(): void
    {
        $this->getJson('/api/v1/email/status', self::SPA_HEADERS)->assertStatus(401);
        $this->getJson('/api/v1/email/messages', self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_authorize_creates_single_use_state_and_readonly_scope(): void
    {
        $user = User::factory()->create();
        $this->login($user);

        $response = $this->postJson('/api/v1/email/oauth/authorize', [], self::SPA_HEADERS);
        $response->assertStatus(200);
        $url = (string) $response->json('url');
        $this->assertStringContainsString('gmail.readonly', urldecode($url));
        $this->assertStringNotContainsString('gmail.send', urldecode($url));
        $this->assertNotEmpty(Cache::get('gmail-oauth-state:' . $user->id));
    }

    public function test_callback_rejects_invalid_or_replayed_state(): void
    {
        $user = User::factory()->create();
        $this->login($user);

        $this->postJson('/api/v1/email/oauth/callback', [
            'code' => 'synthetic-code',
            'state' => 'wrong-state',
        ], self::SPA_HEADERS)->assertStatus(422)->assertJsonFragment(['message' => 'Invalid OAuth state.']);
    }

    public function test_callback_exchanges_code_and_encrypts_tokens(): void
    {
        Http::fake([
            'https://oauth2.googleapis.com/token' => Http::response([
                'access_token' => 'real-looking-access',
                'refresh_token' => 'real-looking-refresh',
                'token_type' => 'Bearer',
                'expires_in' => 3600,
            ], 200),
        ]);

        $user = User::factory()->create();
        $this->login($user);
        $this->postJson('/api/v1/email/oauth/authorize', [], self::SPA_HEADERS)->assertStatus(200);
        $state = Cache::get('gmail-oauth-state:' . $user->id);

        $response = $this->postJson('/api/v1/email/oauth/callback', [
            'code' => 'synthetic-code',
            'state' => $state,
        ], self::SPA_HEADERS);
        $response->assertStatus(201);
        $this->assertSame('connected', $response->json('connection.status'));
        $this->assertNull($response->json('connection.tokens'));

        $connection = EmailAccountConnection::where('user_id', $user->id)->firstOrFail();
        $this->assertSame('connected', $connection->status);
        $this->assertSame('real-looking-access', $connection->tokens['access_token']);
        $this->assertStringNotContainsString('real-looking-access', (string) $connection->getRawOriginal('tokens'));

        // State is single-use.
        $this->postJson('/api/v1/email/oauth/callback', [
            'code' => 'synthetic-code',
            'state' => $state,
        ], self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_sync_imports_classifies_deduplicates_and_associates(): void
    {
        $user = User::factory()->create();
        $connection = $this->connect($user);

        $job = JobListing::create([
            'company_name' => 'Ramp',
            'title' => 'Solutions Consultant',
            'description' => 'Synthetic job description for acceptance.',
        ]);
        $application = Application::create([
            'user_id' => $user->id,
            'job_listing_id' => $job->id,
            'status' => 'draft',
        ]);

        $this->app->bind(GmailApiClientFactory::class, fn () => new FakeGmailApiClientFactory([
            'm1' => [
                'id' => 'm1',
                'thread_id' => 't1',
                'subject' => 'Interview invitation at Ramp for Solutions Consultant',
                'from' => 'Hiring Team <hiring@ramp.com>',
                'snippet' => 'We would like to schedule an interview.',
                'internalDate' => (string) (now()->getTimestampMs()),
                'label_ids' => ['INBOX'],
            ],
            'm2' => [
                'id' => 'm2',
                'thread_id' => 't2',
                'subject' => 'Your application has been received',
                'from' => 'Careers <careers@ashbyhq.com>',
                'snippet' => 'Thank you for applying.',
                'internalDate' => (string) (now()->getTimestampMs()),
                'label_ids' => ['INBOX'],
            ],
            'm3' => [
                'id' => 'm3',
                'thread_id' => 't3',
                'subject' => 'Weekly newsletter',
                'from' => 'News <news@example.test>',
                'snippet' => 'This week in our industry.',
                'internalDate' => (string) (now()->getTimestampMs()),
                'label_ids' => ['INBOX'],
            ],
        ]));

        $this->login($user);
        $first = $this->postJson("/api/v1/email/connections/{$connection->id}/sync", [], self::SPA_HEADERS);
        $first->assertStatus(200)->assertJson(['status' => 'completed', 'imported' => 3, 'skipped' => 0]);
        $this->assertSame(3, EmailMessage::where('user_id', $user->id)->count());

        $interview = EmailMessage::where('gmail_message_id', 'm1')->firstOrFail();
        $this->assertSame('INTERVIEW_INVITATION', $interview->category);
        $this->assertGreaterThanOrEqual(0.55, $interview->confidence);
        $this->assertSame($application->id, $interview->application_id);

        $confirmation = EmailMessage::where('gmail_message_id', 'm2')->firstOrFail();
        $this->assertSame('APPLICATION_CONFIRMATION', $confirmation->category);

        $unknown = EmailMessage::where('gmail_message_id', 'm3')->firstOrFail();
        $this->assertSame('UNKNOWN', $unknown->category);
        $this->assertNull($unknown->application_id);

        $second = $this->postJson("/api/v1/email/connections/{$connection->id}/sync", [], self::SPA_HEADERS);
        $second->assertStatus(200)->assertJson(['status' => 'completed', 'imported' => 0, 'skipped' => 3]);
    }

    public function test_cross_user_cannot_read_or_correct_messages(): void
    {
        $owner = User::factory()->create();
        $other = User::factory()->create();
        $connection = $this->connect($owner);
        $message = EmailMessage::create([
            'user_id' => $owner->id,
            'email_account_connection_id' => $connection->id,
            'gmail_message_id' => 'private-1',
            'subject' => 'Private employer message',
            'category' => 'UNKNOWN',
            'confidence' => 0,
        ]);

        $this->login($other);
        $this->getJson("/api/v1/email/messages/{$message->id}", self::SPA_HEADERS)->assertStatus(404);
        $this->patchJson("/api/v1/email/messages/{$message->id}/classification", [
            'category' => 'JOB_OFFER',
        ], self::SPA_HEADERS)->assertStatus(404);
    }

    public function test_user_correction_overrides_rule_classification(): void
    {
        $user = User::factory()->create();
        $connection = $this->connect($user);
        $message = EmailMessage::create([
            'user_id' => $user->id,
            'email_account_connection_id' => $connection->id,
            'gmail_message_id' => 'correct-1',
            'subject' => 'Potential opportunity',
            'category' => 'UNKNOWN',
            'confidence' => 0,
        ]);

        $this->login($user);
        $this->patchJson("/api/v1/email/messages/{$message->id}/classification", [
            'category' => 'FOLLOW_UP_REQUEST',
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->assertSame('FOLLOW_UP_REQUEST', $message->fresh()->effectiveCategory());
        $this->assertTrue($message->fresh()->user_corrected);
    }

    public function test_disconnect_clears_tokens_and_marks_disconnected(): void
    {
        Http::fake([
            'https://oauth2.googleapis.com/revoke' => Http::response([], 200),
        ]);

        $user = User::factory()->create();
        $connection = $this->connect($user);

        $this->login($user);
        $response = $this->postJson("/api/v1/email/connections/{$connection->id}/disconnect", [], self::SPA_HEADERS);
        $response->assertStatus(200)->assertJson(['connection' => ['status' => 'disconnected']]);
        $this->assertNull($connection->fresh()->tokens);
    }

    public function test_token_refresh_updates_encrypted_tokens(): void
    {
        Http::fake([
            'https://oauth2.googleapis.com/token' => Http::response([
                'access_token' => 'refreshed-access',
                'token_type' => 'Bearer',
                'expires_in' => 3600,
            ], 200),
        ]);

        $user = User::factory()->create();
        $connection = $this->connect($user);
        $connection->update(['token_expires_at' => now()->subMinute()]);

        app(\App\Services\Email\GmailOAuthService::class)->ensureValidToken($connection);

        $connection->refresh();
        $this->assertSame('refreshed-access', $connection->tokens['access_token']);
        $this->assertSame('synthetic-refresh', $connection->tokens['refresh_token']);
        $this->assertTrue($connection->token_expires_at->gt(now()));
    }

    public function test_follow_up_draft_is_generated_without_sending(): void
    {
        \App\Models\AiSetting::current()->update([
            'active_provider' => 'openai',
            'active_model' => 'stub-model',
            'api_keys' => ['openai' => 'synthetic-stub-key'],
            'base_urls' => ['openai' => 'http://stub.test/v1'],
        ]);

        Http::fake([
            'stub.test/v1/chat/completions' => Http::response([
                'choices' => [[
                    'message' => ['content' => json_encode([
                        'subject' => 'Following up on my application',
                        'body' => 'Draft body only. No email was sent.',
                        'missing_information' => ['Preferred contact time'],
                    ])],
                ]],
                'usage' => ['prompt_tokens' => 5, 'completion_tokens' => 5, 'total_tokens' => 10],
            ], 200),
        ]);

        $user = User::factory()->create();
        $connection = $this->connect($user);
        $job = JobListing::create([
            'company_name' => 'Ramp',
            'title' => 'Solutions Consultant',
            'description' => 'Synthetic job.',
        ]);
        $application = Application::create([
            'user_id' => $user->id,
            'job_listing_id' => $job->id,
            'status' => 'applied',
        ]);
        $message = EmailMessage::create([
            'user_id' => $user->id,
            'email_account_connection_id' => $connection->id,
            'application_id' => $application->id,
            'gmail_message_id' => 'follow-2',
            'subject' => 'Interview invitation at Ramp',
            'category' => 'INTERVIEW_INVITATION',
            'confidence' => 0.8,
        ]);

        $this->login($user);
        $response = $this->postJson("/api/v1/email/messages/{$message->id}/follow-up", [], self::SPA_HEADERS);
        $response->assertStatus(201);
        $this->assertTrue($response->json('draft.draft_only'));
        $this->assertSame('Following up on my application', $response->json('draft.subject'));
        $this->assertSame(['Preferred contact time'], $response->json('draft.missing_information'));
    }

    public function test_classification_never_confirms_uncertain_messages(): void
    {
        $service = new EmailClassificationService();
        $result = $service->classify('Hello there', 'Just checking in about the weather.', 'friend@example.test');
        $this->assertSame('UNKNOWN', $result['category']);
        $this->assertLessThan(0.55, $result['confidence']);
    }

    public function test_follow_up_requires_association_and_never_sends(): void
    {
        $user = User::factory()->create();
        $connection = $this->connect($user);
        $message = EmailMessage::create([
            'user_id' => $user->id,
            'email_account_connection_id' => $connection->id,
            'gmail_message_id' => 'follow-1',
            'subject' => 'Interview invitation',
            'category' => 'INTERVIEW_INVITATION',
            'confidence' => 0.8,
        ]);

        $this->login($user);
        $this->postJson("/api/v1/email/messages/{$message->id}/follow-up", [], self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonFragment(['message' => 'Associate this message with an application first.']);
    }
}

/**
 * Synthetic read-only Gmail client used by the feature tests.
 */
final class FakeGmailApiClient implements GmailApiClient
{
    /** @param array<string,array<string,mixed>> $messages */
    public function __construct(private array $messages)
    {
    }

    public function listMessages(?string $historyId = null, ?string $pageToken = null): array
    {
        return [
            'messages' => array_map(fn (string $id) => ['id' => $id], array_keys($this->messages)),
            'next_page_token' => null,
            'history_id' => 'history-1',
        ];
    }

    public function getMessageMetadata(string $messageId): ?array
    {
        return $this->messages[$messageId] ?? null;
    }

    public function profile(): array
    {
        return ['email_address' => 'synthetic@example.test', 'history_id' => 'history-1'];
    }
}

final class FakeGmailApiClientFactory implements GmailApiClientFactory
{
    /** @param array<string,array<string,mixed>> $messages */
    public function __construct(private array $messages)
    {
    }

    public function forConnection(EmailAccountConnection $connection): GmailApiClient
    {
        return new FakeGmailApiClient($this->messages);
    }
}
