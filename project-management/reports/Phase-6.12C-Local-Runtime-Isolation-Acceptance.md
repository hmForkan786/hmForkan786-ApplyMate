# Phase 6.12C — Local Runtime Isolation Acceptance

## Objective

Verify that the local runtime is isolated from XAMPP, production state, and protected resources.

## Scope

- Disposable install root and user-data root.
- MariaDB data directory under disposable user data.
- Runtime state and protected token under disposable user data.
- Laravel configuration through local fallback with disposable MySQL settings.

## Evidence

- MariaDB listened only on `127.0.0.1:3313`.
- Laravel migrated and connected only to `applymate_live`.
- Python Worker loaded its token from the disposable state directory.
- No connection was made to port 3306.
- No production `%APPDATA%\ApplyMate` or `C:\Program Files\ApplyMate` path was used.
- Runtime shutdown did not modify unrelated databases.

## Final verdict

PASS
