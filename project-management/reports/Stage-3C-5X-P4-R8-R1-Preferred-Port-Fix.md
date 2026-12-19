# Stage 3C-5X-P4-R8-R1 — Preferred MariaDB Identity Port Allocation Fix

**Date:** 2026-11-22
**Stage:** 3C-5X-P4-R8-R1
**Type:** Source implementation and test stage (no live execution)
**Verdict:** **PASS — preferred port allocation implemented and tested**

---

## 1. Root cause

The Start lifecycle's `PortAllocator::allocate(role)` always selected the first free port in the role's approved range (3307 for MariaDB). The P3 v2 identity record specifies port 3308. When MariaDB was launched with `--defaults-file=my.ini` (which configures port 3308), it bound to 3308 — not the allocated 3307. The identity gate then verified port 3307, found no listener (MariaDB is on 3308), and returned `PortNotListening` → `Stale` → `identity_verification_failed`.

The allocator had no mechanism to prefer the identity record's configured port.

---

## 2. Files changed

| File | Change |
|---|---|
| `runtime-manager/src/port_alloc.rs` | `allocate()` now accepts `preferred_port: Option<u16>`. Tries preferred port first; if occupied, returns `PreferredPortOccupied` (no silent fallback). If preferred is `None`, preserves existing first-available behavior. Added `InvalidPreferredPort` and `PreferredPortOccupied` error variants. Added `next_allocator_identity()` for unique allocator identities. Added `reservation()` method, `reservation_count()`, made `is_port_reserved()` public. Added `as_str()` and `ALL` const to `ServiceRole`. Added 8 new tests. |
| `runtime-manager/src/startup_plan.rs` | `create_plan()` now accepts `preferred_mariadb_port: Option<u16>` and passes it to `allocator.allocate(ServiceRole::MariaDb, preferred)`. All test callers updated to pass `None`. |
| `runtime-manager/src/orchestration.rs` | `begin_startup()` now accepts `preferred_mariadb_port: Option<u16>` and passes it to `create_plan()`. All test callers updated to pass `None`. |
| `runtime-manager/src/start_lifecycle.rs` | `run_start_lifecycle()` now accepts `preferred_mariadb_port: Option<u16>` and passes it to `begin_startup()`. Removed redundant identity load (moved to server.rs). All test callers updated. |
| `runtime-manager/src/server.rs` | `start_response()` loads the MariaDB identity port from the state dir and passes it as `preferred_mariadb_port` to `run_start_lifecycle()`. |

No other files modified. No `Cargo.lock` change.

---

## 3. API change

### Before
```rust
PortAllocator::allocate(&mut self, role: ServiceRole) -> Result<Reservation, PortAllocationError>
```

### After
```rust
PortAllocator::allocate(
    &mut self,
    role: ServiceRole,
    preferred_port: Option<u16>,
) -> Result<Reservation, PortAllocationError>
```

When `preferred_port` is `Some(port)`:
1. Validates the port is within the role's approved range → `InvalidPreferredPort` if not.
2. Checks if the port is already reserved → `PreferredPortOccupied` if so.
3. Checks if any TCP listener occupies the port → `PreferredPortOccupied` if so.
4. If available, allocates it and returns the reservation.
5. **No silent fallback** — if the preferred port is occupied, returns an error.

When `preferred_port` is `None`:
- Preserves existing behavior: scans the range and picks the first available port.

---

## 4. Allocation behavior before and after

### Before
- `allocate(MariaDb)` → scans 3307..=3317 → picks 3307 (first free) → ServiceSpec.expected_port = 3307
- MariaDB binds to 3308 (from config) → identity gate checks 3307 → PortNotListening → failure

### After
- `start_response` loads identity port (3308) → passes as preferred
- `allocate(MariaDb, Some(3308))` → validates 3308 in range → checks available → allocates 3308 → ServiceSpec.expected_port = 3308
- MariaDB binds to 3308 (from config) → identity gate checks 3308 → listener found → Verified

---

## 5. Test cases and exact results

### New tests (8 in port_alloc.rs)
| Test | Scenario | Result |
|---|---|---|
| `preferred_port_selected_when_available` | Preferred 3308 available → allocated 3308 | PASS |
| `preferred_port_selected_even_when_lower_port_free` | Preferred 3308 even though 3307 free → 3308 | PASS |
| `occupied_preferred_port_returns_conflict` | Preferred 3308 occupied → PreferredPortOccupied | PASS |
| `reserved_preferred_port_returns_conflict` | Preferred 3308 already reserved → PreferredPortOccupied | PASS |
| `no_preference_preserves_existing_behavior` | None → first available (3307) | PASS |
| `invalid_preferred_port_rejected` | Preferred 9999 (out of range) → InvalidPreferredPort | PASS |
| `preferred_port_for_laravel` | Preferred 8081 for Laravel → 8081 | PASS |
| `preferred_port_for_worker` | Preferred 8101 for Worker → 8101 | PASS |

### Existing tests
- All 646 pre-existing tests still pass (with `--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

### Full Rust suite
- **646 tests passed, 0 failed** (`--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

### Cargo.lock
Unchanged: SHA-256 `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935`

---

## 6. Git status summary

- Staged: 0
- Modified (tracked): 21 (unchanged from before)
- Untracked: 39,119 (unchanged)
- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)

No Git state was changed. No staging, commit, reset, stash, or push performed.

---

## 7. Confirmation that no service was started or stopped

- **No process was started, stopped, or terminated.** PID 13428 (P2) and PID 12828 (XAMPP) were not running before this stage and remain not running (not touched). No Runtime Manager serve process was launched.
- **No SQL was executed.** No connection was made to any MariaDB instance.
- **No DPAPI credentials were read or modified.**
- **No database files were modified.**
- **No `.env`, queue jobs, or canonical project files were changed.**
- **No Release binary was built or installed.** (Debug build only, for testing.)
- **No Git state was changed.**

---

## 8. Verdict

**PASS.** The port allocator now accepts an optional preferred port. When provided, it tries that port first and returns an explicit error if occupied (no silent fallback). When `None`, existing behavior is preserved. `start_lifecycle` loads the MariaDB identity port and passes it as the preferred port. 8 new tests pass. All 646 existing tests pass. Cargo check and fmt clean. No live process or database touched.

**Next step:** Rebuild/install the Release binary (R8-R2 or similar) and retry the live Start → Smoke → Stop test (R8). Do not automatically proceed. Stopping for owner review. No next stage auto-started.