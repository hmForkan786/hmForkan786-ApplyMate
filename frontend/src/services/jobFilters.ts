/**
 * Query serialization for job discovery filters.
 *
 * Laravel's `boolean` validation rule accepts `1`, `0`, `"1"`, `"0"`, `true`
 * and `false`, but rejects the literal query strings `"true"` and `"false"`.
 * Axios would serialize a JavaScript boolean as `true`/`false`, producing a
 * 422 from the discovery endpoint. Convert booleans to the canonical `1`/`0`
 * form here. Omitted (undefined/null) values stay omitted so the backend
 * default applies, and every non-boolean value passes through unchanged.
 */
export function serializeJobFilters<T extends object>(filters: T): Record<string, string | number> {
    const params: Record<string, string | number> = {};
    for (const [key, value] of Object.entries(filters)) {
        if (value === undefined || value === null) {
            continue;
        }
        if (typeof value === 'boolean') {
            params[key] = value ? '1' : '0';
        } else {
            params[key] = value as string | number;
        }
    }
    return params;
}
