<?php

namespace App\Services;

/**
 * Protected APP_KEY retrieval contract. Implementations return plaintext only
 * to the caller's memory; no implementation may log or persist key material.
 */
interface RuntimeAppKeyClient
{
    /** Current APP_KEY in canonical `base64:<43 chars>` form. */
    public function currentKey(): string;

    /** At most one previous APP_KEY, or null when none is provisioned. */
    public function previousKey(): ?string;
}
