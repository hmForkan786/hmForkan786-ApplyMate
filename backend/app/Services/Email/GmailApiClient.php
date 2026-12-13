<?php

namespace App\Services\Email;

use App\Models\EmailAccountConnection;
use App\Services\Email\Contracts\GmailApiClient as GmailApiClientContract;
use Illuminate\Support\Facades\Http;

/**
 * HTTP Gmail API client restricted to read-only endpoints.
 *
 * Requests are authenticated with the current access token. A 401 is reported
 * so the sync service can attempt a refresh; nothing is ever written back to
 * the mailbox.
 */
class GmailApiClient implements GmailApiClientContract
{
    private const BASE_URL = 'https://gmail.googleapis.com/gmail/v1/users/me';

    private const TIMEOUT = 20;

    public function __construct(private ?EmailAccountConnection $connection = null)
    {
    }

    public function forConnection(EmailAccountConnection $connection): GmailApiClient
    {
        return new self($connection);
    }

    public function profile(): array
    {
        $data = $this->get('/profile');

        return [
            'email_address' => is_string($data['emailAddress'] ?? null) ? $data['emailAddress'] : null,
            'history_id' => is_string($data['historyId'] ?? null) ? $data['historyId'] : null,
        ];
    }

    public function listMessages(?string $historyId = null, ?string $pageToken = null): array
    {
        $params = ['maxResults' => 100];
        if ($historyId !== null && $historyId !== '') {
            // Incremental sync via Gmail history; metadata only.
            $data = $this->get('/history', array_merge($params, [
                'startHistoryId' => $historyId,
                'historyTypes' => 'messageAdded',
            ]));
            $messages = [];
            foreach ($data['history'] ?? [] as $entry) {
                foreach ($entry['messages'] ?? [] as $message) {
                    if (is_array($message) && isset($message['id'])) {
                        $messages[] = ['id' => (string) $message['id']];
                    }
                }
            }

            return [
                'messages' => $messages,
                'next_page_token' => isset($data['nextPageToken']) ? (string) $data['nextPageToken'] : null,
                'history_id' => isset($data['historyId']) ? (string) $data['historyId'] : null,
            ];
        }

        $data = $this->get('/messages', array_merge($params, $pageToken ? ['pageToken' => $pageToken] : []));
        $messages = [];
        foreach ($data['messages'] ?? [] as $message) {
            if (is_array($message) && isset($message['id'])) {
                $messages[] = ['id' => (string) $message['id']];
            }
        }

        return [
            'messages' => $messages,
            'next_page_token' => isset($data['nextPageToken']) ? (string) $data['nextPageToken'] : null,
            'history_id' => null,
        ];
    }

    public function getMessageMetadata(string $messageId): ?array
    {
        $data = $this->get('/messages/' . rawurlencode($messageId), ['format' => 'metadata']);

        if (! is_array($data) || ! isset($data['id'])) {
            return null;
        }

        $headers = [];
        foreach ($data['payload']['headers'] ?? [] as $header) {
            if (is_array($header) && isset($header['name'])) {
                $headers[strtolower((string) $header['name'])] = (string) ($header['value'] ?? '');
            }
        }

        return [
            'id' => (string) $data['id'],
            'thread_id' => isset($data['threadId']) ? (string) $data['threadId'] : null,
            'subject' => $headers['subject'] ?? null,
            'from' => $headers['from'] ?? null,
            'snippet' => isset($data['snippet']) ? (string) $data['snippet'] : null,
            'internal_date' => isset($data['internalDate']) ? (int) $data['internalDate'] : null,
            'label_ids' => is_array($data['labelIds'] ?? null) ? $data['labelIds'] : [],
        ];
    }

    /**
     * @param array<string,mixed> $query
     * @return array<string,mixed>
     */
    private function get(string $path, array $query = []): array
    {
        if ($this->connection === null || ! is_array($this->connection->tokens)) {
            throw new GmailApiException('Gmail connection is not available.', 401, 'unauthorized');
        }

        $token = $this->connection->tokens['access_token'] ?? null;
        if (! is_string($token) || $token === '') {
            throw new GmailApiException('Gmail access token is not available.', 401, 'unauthorized');
        }

        $response = Http::timeout(self::TIMEOUT)
            ->withToken($token)
            ->get(self::BASE_URL . $path, $query);

        if ($response->status() === 429) {
            throw new GmailApiException('Gmail rate limit exceeded.', 429, 'rate_limited');
        }
        if ($response->status() === 401) {
            throw new GmailApiException('Gmail authorization expired.', 401, 'unauthorized');
        }
        if (! $response->successful()) {
            throw new GmailApiException(
                'Gmail request failed with status ' . $response->status() . '.',
                $response->status(),
                'request_failed'
            );
        }

        $data = $response->json();

        return is_array($data) ? $data : [];
    }
}
