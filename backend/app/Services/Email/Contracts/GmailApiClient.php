<?php

namespace App\Services\Email\Contracts;

/**
 * Minimal read-only Gmail API surface used by ApplyMate.
 *
 * Implementations must never request or use send/modify/delete capabilities.
 * Implementations must never return full message bodies unless explicitly
 * required; metadata and snippets are sufficient for classification.
 */
interface GmailApiClient
{
    /**
     * @return array{ messages: list<array<string,mixed>>, next_page_token: ?string, history_id: ?string }
     */
    public function listMessages(?string $historyId = null, ?string $pageToken = null): array;

    /**
     * @return array<string,mixed>|null
     */
    public function getMessageMetadata(string $messageId): ?array;

    /**
     * @return array{ email_address: ?string, history_id: ?string }
     */
    public function profile(): array;
}
