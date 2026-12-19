import assert from 'node:assert/strict';
import { test } from 'node:test';
import { serializeJobFilters } from '../src/services/jobFilters.ts';

test('enabled booleans serialize as 1', () => {
    assert.deepEqual(serializeJobFilters({ use_preferences: true, include_expired: true }), {
        use_preferences: '1',
        include_expired: '1',
    });
});

test('disabled booleans serialize as 0', () => {
    assert.deepEqual(serializeJobFilters({ use_preferences: false, include_expired: false }), {
        use_preferences: '0',
        include_expired: '0',
    });
});

test('omitted booleans stay omitted so the backend default applies', () => {
    const params = serializeJobFilters({ q: 'engineer', page: 2 });
    assert.deepEqual(params, { q: 'engineer', page: 2 });
    assert.equal('use_preferences' in params, false);
    assert.equal('include_expired' in params, false);
});

test('mixed filters preserve non-boolean values and only normalize booleans', () => {
    assert.deepEqual(
        serializeJobFilters({
            q: 'engineer',
            page: 2,
            per_page: 50,
            sort: 'newest',
            use_preferences: true,
            include_expired: false,
        }),
        {
            q: 'engineer',
            page: 2,
            per_page: 50,
            sort: 'newest',
            use_preferences: '1',
            include_expired: '0',
        },
    );
});

test('literal "true"/"false" query values are never produced', () => {
    const params = serializeJobFilters({ use_preferences: true, include_expired: false });
    assert.equal(params.use_preferences, '1');
    assert.equal(params.include_expired, '0');
    assert.notEqual(params.use_preferences, 'true');
    assert.notEqual(params.include_expired, 'false');
});
