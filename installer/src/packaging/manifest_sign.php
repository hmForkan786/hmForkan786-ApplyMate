<?php
/**
 * Detached Ed25519 signing/verification for ApplyMate payload manifests.
 *
 * Canonicalization mirrors the update engine trust model: remove signature
 * fields, recursively sort keys, and encode deterministic JSON. The private
 * signing key is read only from an owner-provided path outside the repository.
 * No key material, password or private-key content is ever printed.
 */
const ALGORITHM = 'ed25519';
const SIGNATURE_FIELDS = ['signature', 'signature_algorithm', 'key_id'];

function fail(string $reason): void
{
    fwrite(STDERR, $reason . PHP_EOL);
    exit(2);
}

function canonical_payload(array $manifest): string
{
    foreach (SIGNATURE_FIELDS as $field) {
        unset($manifest[$field]);
    }
    return json_encode(
        sort_recursive($manifest),
        JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION
    ) ?: '';
}

function sort_recursive(array $value): array
{
    foreach ($value as $key => $item) {
        if (is_array($item)) {
            $value[$key] = sort_recursive($item);
        }
    }
    if (! array_is_list($value)) {
        ksort($value, SORT_STRING);
    }
    return $value;
}

function read_key(string $path): string
{
    if ($path === '' || ! is_file($path)) {
        fail('trust_anchor_unavailable');
    }
    $key = file_get_contents($path);
    if ($key === false) {
        fail('trust_anchor_unreadable');
    }
    return $key;
}

$action = $argv[1] ?? '';
$manifestPath = $argv[2] ?? '';
if (! in_array($action, ['sign', 'verify'], true)) {
    fail('unknown_action');
}
if ($manifestPath === '' || ! is_file($manifestPath)) {
    fail('manifest_missing');
}
$raw = file_get_contents($manifestPath);
$manifest = json_decode((string) $raw, true);
if (! is_array($manifest)) {
    fail('manifest_invalid_json');
}
if (! function_exists('sodium_crypto_sign_detached') || ! function_exists('sodium_crypto_sign_verify_detached')) {
    fail('signature_support_unavailable');
}

if ($action === 'sign') {
    $secretPath = getenv('APPLYMATE_RELEASE_SECRET_KEY') ?: '';
    $keyId = getenv('APPLYMATE_RELEASE_KEY_ID') ?: '';
    if ($secretPath === '' || $keyId === '') {
        fail('signing_identity_not_configured');
    }
    if (! preg_match('/^[A-Za-z0-9._:-]{1,128}$/', $keyId)) {
        fail('signing_key_id_invalid');
    }
    $secret = read_key($secretPath);
    $signature = sodium_crypto_sign_detached(canonical_payload($manifest), $secret);
    echo json_encode([
        'signature_format' => 'applymate-manifest-signature/1',
        'signature_algorithm' => ALGORITHM,
        'key_id' => $keyId,
        'signature' => base64_encode($signature),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . PHP_EOL;
    exit(0);
}

$publicPath = getenv('APPLYMATE_RELEASE_PUBLIC_KEY') ?: '';
$expectedKeyId = getenv('APPLYMATE_RELEASE_KEY_ID') ?: '';
if ($publicPath === '') {
    fail('trust_anchor_not_configured');
}
$algorithm = strtolower((string) ($manifest['signature_algorithm'] ?? ''));
if ($algorithm !== ALGORITHM) {
    echo json_encode(['verified' => false, 'reason' => 'unsupported_signature_algorithm']) . PHP_EOL;
    exit(1);
}
$keyId = (string) ($manifest['key_id'] ?? '');
if ($expectedKeyId !== '' && ! hash_equals($expectedKeyId, $keyId)) {
    echo json_encode(['verified' => false, 'reason' => 'signature_key_mismatch']) . PHP_EOL;
    exit(1);
}
$signature = base64_decode((string) ($manifest['signature'] ?? ''), true);
if ($signature === false) {
    echo json_encode(['verified' => false, 'reason' => 'signature_malformed']) . PHP_EOL;
    exit(1);
}
$valid = sodium_crypto_sign_verify_detached(
    $signature,
    canonical_payload($manifest),
    read_key($publicPath)
);
echo json_encode([
    'verified' => $valid,
    'reason' => $valid ? 'signature_verified' : 'signature_invalid',
    'key_id' => $keyId,
]) . PHP_EOL;
exit($valid ? 0 : 1);
