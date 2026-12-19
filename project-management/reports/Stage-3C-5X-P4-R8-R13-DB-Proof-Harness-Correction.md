# Stage 3C-5X-P4-R8-R13 — DB Proof Harness Correction

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R13  
**Type:** Harness-only correction and offline validation; **no live acceptance run**  
**Status:** **CORRECTED / OFFLINE VALIDATED — live acceptance deferred to owner**  
**Time used:** approximately 6 minutes (`09:07Z`–`09:13Z`), within the 30–45 minute boundary.

---

## 1. Exact cause of the R12 HTTP 419

R12 reached `/sanctum/csrf-cookie` successfully and received both cookies:

- `XSRF-TOKEN` — URL-encoded CSRF token
- `applymate_session` — the Laravel session cookie

The R12 login code then built the login request incorrectly:

```rust
let xsrf = url_decode(&xsrf_raw);
let csrf_cookie = format!("XSRF-TOKEN={}", xsrf_raw);
...
("X-XSRF-TOKEN", xsrf.as_str()),
("Cookie", csrf_cookie.as_str()),
```

So the `POST /api/v1/auth/login` request carried:

- `X-XSRF-TOKEN` with the decoded CSRF token — correct
- `Cookie: XSRF-TOKEN=<raw>` — **only the CSRF cookie**
- **no `applymate_session` cookie**

Laravel’s CSRF middleware compares `X-XSRF-TOKEN` with the token stored in the session identified by `applymate_session`. Because that session cookie was omitted, there was no matching session token to compare against. The middleware rejected the request with `419 CSRF token mismatch` before `AuthController::login` ran.

R12 then tried to read `applymate_session` from the **login response**:

```rust
let Some(session) = cookie_value(&login_headers, "applymate_session") else { ... };
```

That was too late: the login had already failed, so no successful-session cookie could exist. `/api/v1/user` was therefore never reached. The defect was entirely in harness cookie replay, not in Laravel, Sanctum, MariaDB, or Runtime Manager.

---

## 2. Harness files changed

No repository source file was changed. All work was confined to the temporary harness workspace.

| File | Action | SHA-256 after R13 |
|---|---|---|
| `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r12_acceptance.rs` | **Unchanged**; preserved as R12 evidence | `836C70F869D0164C6A14048271EF8F29956364680E75D4975F5CCC959F4534FA` |
| `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r13_acceptance.rs` | **Created** from R12 with cookie-jar correction, `r13-acceptance-stderr.txt`, and R13 doc header | `21C49251B872D32EC07C57D84D51801B264FA567B7C4326187B3570B22B6A131` |
| `C:\Users\Admin\AppData\Local\Temp\opencode\r13-cookie-replay-tests.rs` | **Created**; offline test source extracted verbatim from R13 cookie functions | `D329AF393ECF8E42150E00D533E3C7C53C33627E498EFBEE54CA75DA95FAB361` |
| `C:\Users\Admin\AppData\Local\Temp\opencode\r13-cookie-replay-tests.exe` | **Created** by `rustc --test` for offline validation only | `A8D61BBAE6DAC010CD05A9600B5DDD438A081B6DDADB7FEE5CE8105FD74F8BE9` |

No `r13_acceptance.exe` release binary was built or launched. The R13 source is prepared and syntax-checked; a future live run requires explicit owner authorization and a harness build under that authorization.

---

## 3. Corrected cookie replay implementation

The R13 harness adds a minimal `CookieJar` in the harness only:

```rust
#[derive(Default)]
struct CookieJar {
    xsrf_raw: Option<String>,
    session: Option<String>,
}

impl CookieJar {
    fn capture(&mut self, headers: &str) {
        if let Some(value) = cookie_value(headers, "XSRF-TOKEN") {
            self.xsrf_raw = Some(value);
        }
        if let Some(value) = cookie_value(headers, "applymate_session") {
            self.session = Some(value);
        }
    }

    fn cookie_header(&self) -> String {
        let mut parts = Vec::new();
        if let Some(value) = &self.xsrf_raw {
            parts.push(format!("XSRF-TOKEN={}", value));
        }
        if let Some(value) = &self.session {
            parts.push(format!("applymate_session={}", value));
        }
        parts.join("; ")
    }

    fn xsrf_decoded(&self) -> Option<String> {
        self.xsrf_raw.as_ref().map(|value| url_decode(value))
    }
}
```

Request flow now:

1. `GET /sanctum/csrf-cookie` with `Origin: http://127.0.0.1:8080`, `Referer: http://127.0.0.1:8080/`, and `Accept: application/json`.
2. Capture **both** `XSRF-TOKEN` and `applymate_session` from the CSRF response.
3. Replay both cookies in the login `Cookie` header.
4. Send the CSRF header as `X-XSRF-TOKEN = url_decode(XSRF-TOKEN raw value)`. Cookie values remain URL-encoded in the `Cookie` header; decoding is applied only to the header value.
5. On successful login, capture the rotated cookies from the login response.
6. Use the rotated session cookie and decoded XSRF token for `GET /api/v1/user` and `POST /api/v1/auth/logout`.

Origin and Referer were already correct in R12 and are preserved. The configured stateful check follows the current request host/port; `127.0.0.1:8080` is the helper-allocated Laravel origin used and verified during R12.

No credential, session ID, CSRF token, bearer token, or password is logged. The only DB-round-trip output is:

```text
LARAVEL_DB_ROUNDTRIP_OK={bool} detail=csrf={status} login=200 user_status={status} authenticated_user_returned={bool} logout_status={status}
```

All IPC/HTTP payload output continues through the existing `redact()` helper.

---

## 4. Offline validation results

No service was started and no live database was contacted. Two validation layers were used.

### 4.1 Extracted cookie-replay unit tests

The exact `redact`, `url_decode`, `cookie_value`, `CookieJar`, and test-module text was extracted from `r13_acceptance.rs` into `r13-cookie-replay-tests.rs`, compiled with the VS 2026 x64 Build Tools environment, and run:

```text
running 5 tests
test cookie_replay_tests::login_cookie_header_replays_session_from_csrf_response ... ok
test cookie_replay_tests::csrf_response_yields_both_cookies ... ok
test cookie_replay_tests::rotated_login_cookies_are_used_for_later_requests ... ok
test cookie_replay_tests::xsrf_header_value_is_url_decoded ... ok
test cookie_replay_tests::redaction_hides_long_secret_like_runs ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

These tests prove:

- both cookies are parsed from the CSRF response;
- the login `Cookie` header contains both cookies, including `applymate_session`;
- `%XX` decoding is applied to the `X-XSRF-TOKEN` value;
- rotated login cookies replace the pre-login cookies for later requests;
- long secret-like runs are redacted.

### 4.2 Whole-harness check

```text
cargo check --bin r13_acceptance
Finished `dev` profile [unoptimized + debuginfo] target(s) in 35.87s
CARGO_CHECK_EXIT=0
```

Only four pre-existing Runtime Manager warnings were reported (`unused variable: status`, `unused variable: keys`, `type alias ProductionHealthProbe is never used`). No R13 error was reported. No release binary was produced and no installed binary was replaced.

---

## 5. PID 15988 read-only identity findings

Read-only verification at `2026-11-24T09:12:57.9916371Z`:

| Item | Finding |
|---|---|
| PID | `15988` |
| Process name | `ApplyMate.RuntimeManager.R11.exe` |
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — matches R11 baseline |
| Parent PID | `15608` |
| Owner | `OFFICE-DESKTOP\Admin` |
| Creation time | `2026-11-24T08:35:23.7112570Z` (`14:35:23` local) |
| Command line | Verified `serve --state-dir … --install-root … --user-data-root … --mariadb-runtime … --mariadb-config … --mariadb-data … --request-timeout-ms 10000 --response-timeout-ms 180000 --instances 8`; no secret on command line |
| Child processes | `CHILD_COUNT=0` |
| Managed runtime processes | `MANAGED_RUNTIME_PROCESSES=0` |
| Listeners | `3308=0`, `8080=0`, `8100=0` |
| Total Runtime Manager processes | `1` — only PID `15988` |
| Singleton mutex | `Local\ApplyMate.RuntimeManager.a304d6e20cea167d`; `OpenMutexW` succeeded with last error `203` (`ERROR_ALREADY_EXISTS`), confirming the named mutex object remains present |
| Mutex interpretation | With exactly one Runtime Manager process and the named mutex present, PID `15988` remains the singleton owner. The probe opened and closed only its own handle; it did not release or alter helper ownership. |

No process was terminated, suspended, restarted, or signalled. PID `15988` was left exactly as found.

---

## 6. Separate live acceptance — scheduling decision

**Do not launch a fresh Runtime Manager for a separate live acceptance while PID `15988` remains.** The singleton mutex is still present and there is exactly one Runtime Manager process; a second launch would conflict.

The corrected R13 harness does support attach mode:

```text
r13_acceptance.exe --attach 15988
```

A future live DB-proof acceptance may therefore be scheduled only after explicit owner authorization, using one of these paths:

1. **Attach-mode acceptance:** reuse PID `15988` without launching another Runtime Manager; or
2. **Fresh-launch acceptance:** only after the owner explicitly authorizes retirement of PID `15988` and a supported transition. No retirement was performed in R13.

This task did **not** run a live acceptance. No login, DB round-trip, Start, Stop, or service lifecycle action was executed.

---

## 7. Explicit safety confirmation

| Constraint | Confirmation |
|---|---|
| Harness-only changes | Yes — only files under `C:\Users\Admin\AppData\Local\Temp\opencode` were created/checked |
| Laravel source | Unchanged |
| Sanctum / middleware configuration | Unchanged |
| Runtime Manager source | Unchanged |
| Rebuild / reinstall | None of the installed binaries was rebuilt or reinstalled; `cargo check` was metadata-only and no R13 release binary was produced |
| Credentials / DPAPI | Unchanged — all seven protected records still match baseline: `app_db`, `app_key`, `db_admin`, `db_probe`, `db_shutdown`, `runtime_control`, `worker_token` all `MATCH=True` |
| Credential disclosure | None — no password, token, session ID, CSRF value, `APP_KEY`, or protected config value was printed or reproduced |
| XAMPP / bystanders | Not touched |
| Database | No DML, migration, schema change, or queue processing; no live DB connection was made by R13 |
| Process termination | None — PID `15988` and all other processes were left untouched |
| Live acceptance | Not launched |
| Git | `93` working-tree entries, `0` staged; no stage, commit, reset, stash, or push |
| R8 / R11 binaries | Unchanged — R8 `73CC0095…771E9`, R11 `22F08578…BB51EC` |
| Backups | All four `runtime-activity.json*` artifacts preserved |
| XAMPP services | Unchanged |
| Tauri | Not started |

**Conclusion:** The harness defect is corrected and offline-validated. R12’s `419` was caused solely by replaying `XSRF-TOKEN` without `applymate_session`. The live DB proof remains deferred pending explicit owner authorization; no second live acceptance was run in R13.
