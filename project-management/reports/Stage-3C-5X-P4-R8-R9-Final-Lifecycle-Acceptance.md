# Stage 3C-5X-P4-R8-R9 — Final Runtime Lifecycle Acceptance Using R8 Release

**Date:** 2026-11-23 / 2026-11-24
**Stage:** 3C-5X-P4-R8-R9
**Type:** Live Runtime Manager acceptance using installed R8 Release
**Verdict:** **PARTIAL — BLOCKED at Laravel startup readiness.** Two bounded attempts were made. Preflight was Ready and MariaDB started and became ready, but the helper's Laravel readiness probe failed on its first attempt in both runs because the first Laravel HTTP request took 10–19 s, exceeding the helper's 12 s multi-probe readiness budget. The Python Worker was never launched, the smoke/DB-round-trip phase was never reached, and Runtime Manager Stop was blocked with `activity_unknown`. No force-kill, credential change, record modification, source change, rebuild, or reinstall occurred.

---

## 1. R8 binary and preflight gates

| Gate | Result |
|---|---|
| Installed R8 path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R8.exe` |
| Expected SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` |
| Observed SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` — **MATCH** |
| Runtime Manager processes before run | 0 |
| Singleton mutex | Available (`OpenMutexW` returned no handle, `err=2`) for `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` |
| P3 v2 state directory | Present, 13 files, `install.id` parsed as `a304d6e20cea167d` |
| Seven credential files | All seven SHA-256 values matched the R6/P3 baseline — **all intact** |
| Ports before run | 3308, 8080, 8100 all free |
| Bystanders at preflight | XAMPP/P2 PIDs 15184, 5756, 15444 alive; Wondershare PID 14456 alive; Git 93 working-tree entries, 0 staged |
| Rebuild / reinstall | None |

---

## 2. Clean activity session

The previous session file was preserved by moving it aside; no state directory or unrelated metadata was deleted.

| Attempt | Previous content | Backup |
|---|---|---|
| 1 | `{"state":"exit_requested","requests":[],"leases":[]}` (SHA-256 `B1E37CDDD250F81969ED364A47522E945EA8B122356EEA64DFE895352A9FDDDF`) | `runtime-activity.json.pre-R9-20261123-202115` |
| 2 | 0-byte file left by attempt 1 | `runtime-activity.json.pre-R9-attempt1-20261124-130847` |

After attempt 2, the Laravel-owned store contains a fresh session:

```json
{"state":"accepting","requests":[],"leases":[]}
```

`exit_requested` was not inherited. All previous activity backups remain intact.

---

## 3. Preflight result (both attempts)

Authenticated IPC through the R8 helper using the established P3 v2 paths:

```text
User data:       C:\ApplyMate-Integration-Test\appdata\ApplyMate          (state-dir: ...\mariadb-v2-state)
MariaDB runtime: C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2
MariaDB config:  C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini
MariaDB data:    C:\ApplyMate-Integration-Test\data\mariadb-v2
Port from identity record: 3308
```

```text
Attempt 1: PREFLIGHT_OK=true CODE=OK ms=2739
Attempt 2: PREFLIGHT_OK=true CODE=OK ms=2898
overall="ready", blocked_services=[], service_eligibility={mariadb:true, laravel:true, worker:true}
```

Identity-record port 3308 matched the expected port. Preflight detected MariaDB 10.11.20 (`Ver 10.11.20-MariaDB for Win64 on AMD64`) and PHP 8.4.28.

---

## 4. Start result and process evidence

### Attempt 1

```text
HELPER_PID=3632 (ApplyMate.RuntimeManager.R8.exe)
PIPE_READY=true  HELLO_OK=true
IPC start ms=15753
START_OK=false CODE=START_PARTIAL
{"status":"partially_started","lifecycle":"failed","running":1,
 "services":[
   {"service":"mariadb","role":"mariadb","port":3308,"state":"running","code":"ok","failed_checks":[]},
   {"service":"laravel","role":"laravel","port":8080,"state":"readiness_failed","code":"readiness_failed","failed_checks":[]}],
 "quarantine":[]}
```

Helper log evidence (timestamps UTC):

```text
13:21:43 service=mariadb process_created port=3308 → process_identity_verified → readiness_succeeded attempts=1
13:21:43 service=laravel process_created port=8080 → job_assigned → process_identity_verified
13:21:51 service=laravel readiness_failed code=readiness_failed attempts=1
13:21:51 startup_partially_completed running=1
```

### Attempt 2

```text
HELPER_PID=1700
PIPE_READY=true  HELLO_OK=true
IPC start ms=14270
START_OK=false CODE=START_PARTIAL
(same service states as attempt 1)
```

Helper log evidence:

```text
13:09:06 service=mariadb process_created port=3308 → verified → readiness_succeeded attempts=1
13:09:06 service=laravel process_created port=8080 → job_assigned
13:09:11 service=laravel process_identity_verified
13:09:14 service=laravel readiness_failed code=readiness_failed attempts=1
13:09:14 startup_partially_completed running=1
```

The helper independently verified each launched process's identity and assigned it to its job before probing. The Python Worker was not launched because the lifecycle had already failed after Laravel. Child PIDs were not inventoried by the harness because it exits the normal smoke path immediately on `START_PARTIAL`; no child was force-terminated.

---

## 5. Root cause of the readiness failure

Attempt 2 included targeted diagnostics:

```text
PARTIAL_SPA status=0 ms=10018 body=
PARTIAL_HEALTH status=200 ms=9993
  body={"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy","timestamp":"2026-11-24T07:09:34+00:00"}
PARTIAL_ACTIVITY={"state":"accepting","requests":[],"leases":[]}
```

- The helper's Laravel probe requires multiple HTTP observations (`/up`, SPA shell/asset, `/api/v1/health`) within `DEFAULT_READINESS_TIMEOUT_MS = 12_000` (`start_lifecycle.rs:58`).
- In both attempts, the PHP development server accepted the helper's first request but did not complete it until 17–19 s later. A direct health request completed with HTTP 200 only after ~10 s; the SPA shell probe timed out at the harness's 10 s client timeout.
- Helper log shows the first successful AppKey `CHALLENGE`/`OK`/`APP_KEY_PREVIOUS_MISSING` sequence occurring ~10 s **after** the helper had already declared readiness failure. In the successful R6 run the same sequence completed ~0.5 s after Laravel identity verification.
- Therefore the blocker is **first-request latency in the registered Laravel process exceeding the helper's bounded startup readiness window**, not preflight, not MariaDB, not the R8 shutdown-identity fix, and not a credential or port conflict.

A healthy `PARTIAL_HEALTH` response proves the protected runtime configuration was delivered to the registered Laravel process (the provider fails closed otherwise), but it does **not** prove an SQL round trip.

---

## 6. Smoke tests not reached

| Required check | Result |
|---|---|
| Laravel health × 6 sequential | Not run — lifecycle failed during Start |
| Laravel health × 8 concurrent | Not run — lifecycle failed during Start |
| Worker authenticated health / 401 / activity | Not run — Worker never launched |
| Authenticated DB-backed Laravel API request (`GET /api/v1/user`) | Not run — no healthy lifecycle. The harness is prepared to use the seeded existing user with same-origin Sanctum session auth (login, no token record), but this was never executed |
| Runtime Manager status/health after full start | Not run |
| Standalone PHP CLI for protected config | Not used |

---

## 7. Stop result and port release

```text
Attempt 1: CLEANUP_STOP_OK=false CODE=STOP_BLOCKED ms=5019
           reasons=["activity_unknown"]
Attempt 2: CLEANUP_STOP_OK=false CODE=STOP_BLOCKED ms=4042
           reasons=["activity_unknown"]
```

The activity store existed locally as `accepting`, but the helper's Stop precheck queries Laravel's `/api/v1/runtime/activity`; with the Laravel process still slow after the failed start, that observation was `unknown`, so Stop failed closed before attempting any service shutdown. **No graceful shutdown timings were obtained and no Runtime Manager Stop success was recorded.**

Post-run observation: no Runtime Manager, MariaDB, PHP, or managed Python Worker processes remain and ports 3308, 8080, 8100 are free. The harness issued no force-kill and no process-name cleanup; the processes disappeared after the harness/helper sessions ended. This is not equivalent to a verified graceful RM Stop.

---

## 8. Data and safety confirmation

| Item | Result |
|---|---|
| Seven P3 credential hashes | Re-verified after both attempts: all 7 match baseline; none accessed for value, rotated, or reprovisioned |
| P3 state directory | Present, 13 files, unchanged structure |
| Activity backups | All preserved, including both R9 backups; no file or backup deleted |
| Application records / queue jobs | No DML, no account/record creation, no queue processing, no login executed. MariaDB's own engine wrote runtime/redo files on startup (data-dir newest write 2026-11-24 13:09:36), but no application row was created or changed |
| Canonical source | Unmodified |
| Git | 93 working-tree entries, 0 staged; no commit/push/reset/staging |
| R8 binary | Hash unchanged; no rebuild or reinstall |
| P2 / XAMPP / Wondershare / unrelated | Not touched by this stage. They were alive at preflight. After the host clock advanced ~17 h between the two attempts, the post-action check found PIDs 15184, 5756, 15444 and 14456 absent; no action was taken to stop or restart them |
| Force termination | None issued by this stage |

---

## 9. Final verdict

**PARTIAL / BLOCKED at Laravel startup readiness.**

The R8 executable and all preflight gates are correct. MariaDB starts and verifies successfully, but the registered Laravel process takes 10–19 s to answer its first requests in both attempts, exceeding the helper's 12 s bounded readiness window. Consequently the Worker never starts, no smoke or SQL round-trip evidence is collected, and Runtime Manager Stop fails closed with `activity_unknown`.

The complete Start → Smoke → Graceful Stop sequence did **not** succeed, so this stage cannot be marked PASS. Per the 60–90 min target, investigation stops here for owner review. No Tauri integration was started.
