import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { sanitizeText, sanitizeValue } from '../src/services/logger.ts';

describe('logger secret redaction', () => {
    test('redacts credential-looking object keys at any depth', () => {
        const input = {
            user: 'alice',
            password: 'hunter2',
            nested: { api_token: 'abc123', count: 3 },
            headers: { Authorization: 'Bearer xyz', 'X-Custom': 'keep-me' },
        };
        const out = sanitizeValue(input) as Record<string, unknown>;

        assert.equal(out.password, '[redacted]');
        const nested = out.nested as Record<string, unknown>;
        assert.equal(nested.api_token, '[redacted]');
        assert.equal(nested.count, 3);
        const headers = out.headers as Record<string, unknown>;
        assert.equal(headers.Authorization, '[redacted]');
        assert.equal(headers['X-Custom'], 'keep-me');
        assert.equal(out.user, 'alice');
    });

    test('scrubs bearer tokens and key=value secrets from free text', () => {
        const out = sanitizeText('Authorization: Bearer abc.def.ghi password=hunter2 done');
        assert.ok(!out.includes('abc.def.ghi'), 'bearer token must be redacted');
        assert.ok(!out.includes('hunter2'), 'password value must be redacted');
        assert.ok(out.includes('[redacted]'));
    });

    test('truncates oversized text and preserves primitives', () => {
        assert.equal(sanitizeText('x'.repeat(5000)).length, 2000);
        assert.equal(sanitizeValue(42), 42);
        assert.equal(sanitizeValue(true), true);
        assert.equal(sanitizeValue(null), null);
    });

    test('serializes Error objects without stack or secrets', () => {
        const out = sanitizeValue(new Error('boom token=abc123')) as Record<string, unknown>;
        assert.equal(out.name, 'Error');
        assert.ok(!String(out.message).includes('abc123'));
    });
});
