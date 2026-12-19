# Master Recovery Report — Installed Startup Failure (Approval-Gated 3-Step Plan)

**Date:** 2026-12-11 (evening, local +06)
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate` · **HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (unchanged) · **Staged:** 0 · **Entries:** 256 (unchanged)
**Execution rule for this task:** each step requires explicit user approval before it starts; no step executes without it. No commit in this task. No push. No `git add -A`. No force termination (`taskkill /F`, `Stop-Process -Force`) at any point. XAMPP MySQL (3306, PID 924) is never touched.

## Step 1 — Stop the old instance via the supported path: **FAIL (blocked, awaiting user Windows restart)**

**Approval status:** Granted by user via interactive confirmation for Step 1 only (pipe graceful-stop attempt first; force-stop prohibited).

Baseline recorded before the attempt (read-only):

| PID | Process | Created | Executable | Notes |
|---|---|---|---|---|
| 14656 | ApplyMate.RuntimeManager.exe | 2026-12-11 19:20:17 | `C:\p16\localappdata9\Programs\ApplyMate\ApplyMate.RuntimeManager.exe` | `serve --state-dir %APPDATA%\ApplyMate\runtime-state --install-root C:\p16\...\ApplyMate --user-data-root %APPDATA%\ApplyMate` |
| 14120 | mysqld.exe | 2026-12-11 19:20:18 | `C:\p16\...\runtime\mariadb\bin\mysqld.exe` | `--defaults-file=%APPDATA%\ApplyMate\mariadb\my.ini`; datadir under real `%APPDATA%\ApplyMate\database`; listening 127.0.0.1:3313 |
| 924 | mysqld.exe (XAMPP) | 2026-12-11 21:11:53 | `C:\xampp\mysql\bin\mysqld.exe` | Port 3306 — out of scope, observed only |

Attempt (authenticated APPLYRM2 control pipe, `runtime_pipe_client.ps1 -Command stop`, token read internally by the client and never displayed):

```
exit 3  {"ok":false,"code":"STOP_BLOCKED","message":"stop prerequisites unavailable","data_length":148,"command":"stop"}
```

Post-attempt verification: PID 14656 alive, PID 14120 alive, PID 924 alive; ports 3313/3306 still listening; `startup-status.json` unchanged (still the 21:20:53 `database_locked_by_pid_14120` record). The refusal is correct fail-closed behavior: this half-dead instance was started by the Python orchestrator, so the Runtime Manager lifecycle holds no registered plan and its pipe stop has no prerequisites to act on.

Per the task rules the step stops here — no force-stop was used or attempted. The user elected the Step 1.5 alternative: **they will restart Windows themselves.** Evidence hashes recorded at stop point (laravel.log byte-identical to task start; startup-status.json identical to the recovery-task end hash; helper.log advances only by the live helper's own idle appends, including handling the stop attempt):

- `startup-status.json` — 563 B, mtime 2026-12-11T21:30:31+06:00, SHA-256 `5D85B3E70FE204408D30770426183FAD08DAE28063BE1B1411E206DF2D6B0F13`
- `laravel.log` — 8964 B, mtime 2026-12-11T19:20:35+06:00, SHA-256 `FB16EE08795B0D28745F1745238F105F962A91393CBC05062F4543302D08CB7A`
- `helper.log` — 2,883,674 B at record time, SHA-256 `F14F7ECDD3D0F8C3C6173948356BF800DECA10D76A45BD271B7AC9F85CE259A6` (live-appending)

## Step 2 — Fixed build + isolated re-verification, then installed update: **SKIPPED**

Not started. Its precondition (Step 1 success executed by this task) is not met, and its approval checkbox was not granted. Nothing was built, backed up, or overwritten. After the user's Windows restart, Step 2 requires fresh explicit approval and a re-check that PIDs 14120/14656 are gone and port 3313 is free before any isolated rebuild/update work.

## Step 3 — MariaDB long-path + queue/scheduler: **SKIPPED**

Not started (conditional on Step 2). The isolated-qualification findings stand as previously documented in `STARTUP-RECOVERY-REPORT.md`: MariaDB `--defaults-file` long-datadir EINVAL (mitigated in tests via short subst paths; production `%APPDATA%` paths are short and unaffected) and queue/scheduler absent from the orchestrator acceptance layout. No code was changed in this task.

## Preservation evidence

- Old processes **14120 / 14656 / 924**: alive at task end with original creation times; never stopped, restarted, or terminated by this task.
- Real `%APPDATA%\ApplyMate`: no file written, moved, or deleted by this task. The only interaction was the authenticated pipe stop attempt (control protocol) and read-only hashing/listing. No `pac*.tmp` was touched.
- Installed trees (`%LOCALAPPDATA%\Programs\ApplyMate`, `C:\p16\...`): untouched. Shortcuts untouched. No production `.env`, APP_KEY, DB password, control token, or worker secret was displayed or committed.
- Git: HEAD `c4231ed`, staged 0, 256 entries before and after (this report file sits inside the already-untracked `project-management/` tree). No add/commit/push/stash/checkout performed.

## Remaining owner actions

1. **Restart Windows yourself** (your chosen path). After restart, confirm PIDs 14120/14656 are gone and port 3313 is free; report back here.
2. **Grant Step 2 approval** explicitly — only then: rebuild from current source, re-run the isolated qualification (PHP cache-path, full startup, restart, shutdown) with the new build, back up the installed tree to a new folder, and update via the supported installer/update path only if no locking process remains.
3. **Grant Step 3 approval** after Step 2 — MariaDB long-path remedy proposal and queue/scheduler investigation/fix, each with its own tests.
4. **Production gate remains blocked** (D-03…D-07 payload qualification, D-09 redistribution, D-11 signing): no production installer may be built or published until those owner decisions complete. Installed update in Step 2 is a test-runtime deploy only.

## Final verdict

**BLOCKED — Step 1: pipe graceful stop correctly refused (`STOP_BLOCKED`, exit 3); awaiting user Windows restart before any further step.**
