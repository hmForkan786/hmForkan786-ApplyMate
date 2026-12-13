<?php

namespace App\Services\Email;

use App\Models\EmailAccountConnection;
use App\Models\EmailMessage;
use App\Models\EmailSyncState;
use App\Services\Email\Contracts\GmailApiClientFactory;

/**
 * Read-only Gmail synchronization.
 *
 * Imports metadata only, deduplicates by Gmail message id, classifies each
 * message deterministically, associates it with an application when the
 * evidence is explicit, and records honest sync state.
 */
class EmailSyncService
{
    private const MAX_PAGES = 5;

    public function __construct(
        private GmailApiClientFactory $clientFactory,
        private GmailOAuthService $oauth,
        private EmailClassificationService $classifier,
        private EmailAssociationService $associator,
    ) {
    }

    /**
     * @return array{status:string,imported:int,skipped:int,error:?string}
     */
    public function sync(EmailAccountConnection $connection): array
    {
        $state = EmailSyncState::firstOrCreate(
            ['email_account_connection_id' => $connection->id],
            ['status' => 'idle']
        );

        if ($state->rate_limited_until && $state->rate_limited_until->gt(now())) {
            return [
                'status' => 'rate_limited',
                'imported' => 0,
                'skipped' => 0,
                'error' => 'Gmail rate limit active until ' . $state->rate_limited_until->toIso8601String(),
            ];
        }
        if (! $connection->isConnected()) {
            return ['status' => 'failed', 'imported' => 0, 'skipped' => 0, 'error' => 'Gmail account is not connected.'];
        }

        $state->update(['status' => 'running', 'last_attempt_at' => now(), 'last_error' => null]);
        $imported = 0;
        $skipped = 0;

        try {
            $this->oauth->ensureValidToken($connection);
            $client = $this->clientFactory->forConnection($connection);
            $profile = $client->profile();
            if ($profile['email_address']) {
                $connection->update(['email_address' => $profile['email_address']]);
            }

            $pageToken = null;
            $pages = 0;
            $historyId = $connection->history_id;
            $latestHistoryId = $profile['history_id'];

            do {
                $result = $client->listMessages($historyId, $pageToken);
                foreach ($result['messages'] as $item) {
                    $gmailId = (string) ($item['id'] ?? '');
                    if ($gmailId === '') {
                        $skipped++;
                        continue;
                    }

                    $exists = EmailMessage::where('email_account_connection_id', $connection->id)
                        ->where('gmail_message_id', $gmailId)
                        ->exists();
                    if ($exists) {
                        $skipped++;
                        continue;
                    }

                    $metadata = $client->getMessageMetadata($gmailId);
                    if ($metadata === null) {
                        $skipped++;
                        continue;
                    }

                    $message = $this->storeMetadata($connection, $gmailId, $metadata);
                    $this->classifier->apply($message);
                    $this->associator->associate($message);
                    $imported++;
                }

                $pageToken = $result['next_page_token'];
                $pages++;
            } while ($pageToken !== null && $pages < self::MAX_PAGES);

            if ($latestHistoryId) {
                $connection->update(['history_id' => $latestHistoryId]);
            }
            $connection->update(['last_synced_at' => now(), 'last_error' => null]);

            $state->update([
                'status' => 'completed',
                'last_success_at' => now(),
                'last_error' => null,
                'last_history_id' => $latestHistoryId,
                'messages_imported' => $imported,
                'messages_skipped' => $skipped,
            ]);

            return ['status' => 'completed', 'imported' => $imported, 'skipped' => $skipped, 'error' => null];
        } catch (GmailApiException $e) {
            $error = $e->isRateLimited()
                ? 'Gmail rate limit reached. Synchronization paused.'
                : ($e->isAuthorizationFailure()
                    ? 'Gmail authorization failed. Reconnect the account.'
                    : 'Gmail synchronization failed.');

            $state->update([
                'status' => 'failed',
                'last_error' => $error,
                'rate_limited_until' => $e->isRateLimited() ? now()->addMinute() : null,
            ]);
            $connection->update(['last_error' => $error, 'status' => $e->isAuthorizationFailure() ? 'error' : $connection->status]);

            return ['status' => $e->isRateLimited() ? 'rate_limited' : 'failed', 'imported' => $imported, 'skipped' => $skipped, 'error' => $error];
        } catch (\Throwable $e) {
            $error = 'Gmail synchronization failed.';
            $state->update(['status' => 'failed', 'last_error' => $error]);
            $connection->update(['last_error' => $error]);

            return ['status' => 'failed', 'imported' => $imported, 'skipped' => $skipped, 'error' => $error];
        }
    }

    /**
     * @param array<string,mixed> $metadata
     */
    private function storeMetadata(EmailAccountConnection $connection, string $gmailId, array $metadata): EmailMessage
    {
        $from = (string) ($metadata['from'] ?? '');
        [$senderName, $senderEmail] = $this->parseFrom($from);
        $internalDate = (int) ($metadata['internalDate'] ?? 0);

        return EmailMessage::create([
            'user_id' => $connection->user_id,
            'email_account_connection_id' => $connection->id,
            'gmail_message_id' => $gmailId,
            'thread_id' => $metadata['thread_id'] ?? null,
            'subject' => $this->truncate($metadata['subject'] ?? null, 500),
            'sender_email' => $senderEmail,
            'sender_name' => $senderName,
            'snippet' => $metadata['snippet'] ?? null,
            'received_at' => $internalDate > 0 ? now()->createFromTimestampMs($internalDate) : null,
            'category' => 'UNKNOWN',
            'confidence' => 0,
            'classification_source' => 'rules',
            'metadata' => [
                'label_ids' => $metadata['label_ids'] ?? [],
            ],
        ]);
    }

    /**
     * @return array{0: ?string, 1: ?string}
     */
    private function parseFrom(string $from): array
    {
        if ($from === '') {
            return [null, null];
        }
        if (preg_match('/^\s*(.+?)\s*<([^>]+)>\s*$/', $from, $matches) === 1) {
            return [trim($matches[1], '" '), strtolower(trim($matches[2]))];
        }

        return [null, strtolower(trim($from))];
    }

    private function truncate(mixed $value, int $length): ?string
    {
        if ($value === null) {
            return null;
        }

        return mb_strcut((string) $value, 0, $length);
    }
}
