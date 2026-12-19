<?php

namespace App\Services;

use Illuminate\Support\Facades\File;

/**
 * Publisher authenticity verification for update manifests.
 *
 * A SHA-256 checksum proves integrity only. Publisher identity is proven by a
 * detached signature over a canonical manifest payload. Production trust is
 * disabled until an owner-provisioned public key is configured; test keys are
 * only ever supplied through a disposable acceptance configuration.
 */
class UpdateTrustService
{
    private const SIGNATURE_FIELDS = ['signature', 'signature_algorithm', 'key_id'];

    public function required(): bool
    {
        return (bool) config('updates.signature.required', false);
    }

    public function configured(): bool
    {
        $path = (string) (config('updates.signature.public_key_path') ?? '');

        return $path !== '' && File::exists($path);
    }

    /**
     * Canonical, deterministic bytes covered by the signature.
     */
    public function canonicalPayload(array $manifest): string
    {
        $payload = $manifest;
        foreach (self::SIGNATURE_FIELDS as $field) {
            unset($payload[$field]);
        }

        return json_encode(
            $this->sortRecursive($payload),
            JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION
        ) ?: '';
    }

    /**
     * @return array{verified: bool, reason: string}
     */
    public function verify(array $manifest, ?bool $required = null): array
    {
        // Trust material implies enforcement: once a verification key is
        // configured, an unsigned manifest must not silently pass.
        $required ??= $this->required() || $this->configured();

        $signature = (string) ($manifest['signature'] ?? '');
        $keyId = (string) ($manifest['key_id'] ?? '');
        $algorithm = strtolower((string) ($manifest['signature_algorithm'] ?? config('updates.signature.algorithm', 'ed25519')));

        if (! $required) {
            // Verification is optional, but a supplied signature must still be
            // well-formed and verifiable when key material exists.
            if ($signature === '') {
                return ['verified' => true, 'reason' => 'signature_not_required'];
            }
        }

        if ($signature === '') {
            return ['verified' => false, 'reason' => 'signature_missing'];
        }

        if ($algorithm !== 'ed25519') {
            return ['verified' => false, 'reason' => 'unsupported_signature_algorithm'];
        }

        if (! function_exists('sodium_crypto_sign_verify_detached')) {
            return ['verified' => false, 'reason' => 'signature_support_unavailable'];
        }

        if (! $this->configured()) {
            return ['verified' => false, 'reason' => 'trust_not_configured'];
        }

        $expectedKeyId = (string) (config('updates.signature.key_id') ?? '');
        if ($expectedKeyId !== '' && ! hash_equals($expectedKeyId, $keyId)) {
            return ['verified' => false, 'reason' => 'signature_key_mismatch'];
        }

        $publicKey = File::get((string) config('updates.signature.public_key_path'));
        $decodedSignature = base64_decode($signature, true);
        if ($decodedSignature === false) {
            return ['verified' => false, 'reason' => 'signature_malformed'];
        }

        $valid = sodium_crypto_sign_verify_detached(
            $decodedSignature,
            $this->canonicalPayload($manifest),
            $publicKey
        );

        return $valid
            ? ['verified' => true, 'reason' => 'signature_verified']
            : ['verified' => false, 'reason' => 'signature_invalid'];
    }

    private function sortRecursive(array $value): array
    {
        foreach ($value as $key => $item) {
            if (is_array($item)) {
                $value[$key] = $this->sortRecursive($item);
            }
        }

        if (! array_is_list($value)) {
            ksort($value, SORT_STRING);
        }

        return $value;
    }
}
