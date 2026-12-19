# WebView2 Guard — Final Completion Report

- **Date:** 2026-12-13 (Asia/Dhaka, UTC+06:00)
- **Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
- **Installed tree:** `C:\p16\localappdata9\Programs\ApplyMate` (junction to the Prompt16 installer staging tree)
- **Overall result: PASS** — services and desktop shell were left running; nothing was stopped or rolled back.

## Step results

| Step | Result | Evidence |
|---|---|---|
| Preconditions | PASS | HEAD `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`; staged 0; no ApplyMate process; ports 3313/3314/8080/8100 free; XAMPP mysqld PID 6732 on 3306 present and untouched throughout; installed launcher SHA matched the expected `FF1DCAD7…C2E1F55D`. |
| 1. Guard patch (repo launcher) | PASS | Only lines 139–141 changed (see diff below). |
| 2. Related test + syntax check | PASS | New test `test_launcher_sets_webview2_folder_only_when_runtime_exists` (`installer/src/tests/test_packaging.py:130`): targeted run 1 test OK; full `OfflineHardeningTests` class 4 tests OK. PowerShell `[Parser]::ParseFile`: 0 errors for both repo and installed launcher. |
| 3. Backup | PASS | `C:\p16-prepatch-webview2-20261213-161731\` created before deployment, containing `ApplyMate-launch.ps1`, `payload-manifest.json`, `SHA256SUMS.txt`. Backup SHAs match the recorded old SHAs. |
| 4. Deploy repo → installed | PASS | Pre-copy diff (backup vs patched repo) is exactly the one guard hunk; after copy, repo and installed SHAs are identical. |
| 5. Manifest update + full verify | PASS | Only the `ApplyMate-launch.ps1` entry and `aggregate_sha256` changed (see below); full entries+aggregate verify PASS. Note on strict sweep below. |
| 6. Start services with `-NoShell`; health; log | PASS* | All components RUNNING; both health endpoints 200 with expected JSON; `laravel.log` unchanged (0 new lines, 0 fatal/CRITICAL). *Exit-code capture caveat below. |
| 7. WebView2 child of `ApplyMate.exe` | PASS | 1 direct `msedgewebview2.exe` child (PID 14424) whose parent is `ApplyMate.exe` (PID 17276); 6 processes in the ApplyMate WebView2 tree. Shell left running. Method note below. |
| 8/9. Leave running on PASS | PASS | Services, shell, and WebView2 tree still running at final snapshot (16:39–16:40). No force-kill, no rollback, no service stop was performed at any point. |

## Step 1–4: launcher change, hashes, backup, deployment

Guard added at `installer/src/applymate-launch.ps1` lines 139–141 (when `runtime\webview2` is absent the variable is neither set nor unset — it is left untouched):

```diff
-$env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = Join-Path $root 'runtime\webview2'
+if (Test-Path -LiteralPath (Join-Path $root 'runtime\webview2') -PathType Container) {
+    $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = Join-Path $root 'runtime\webview2'
+}
```

| File | Before | After |
|---|---|---|
| Repo `installer/src/applymate-launch.ps1` | 8,120 B / `FF1DCAD761A99FBC4C7F259DA82FC60C76DDAA81F967DF33AB748B68C2E1F55D` | 8,213 B / `0A05B0659BB8FC2DA216BB61102EB85E3F5ACCAFDFC584E483AAE29ECDF438AA` |
| Installed `ApplyMate-launch.ps1` | 8,120 B / `FF1DCAD761A99FBC4C7F259DA82FC60C76DDAA81F967DF33AB748B68C2E1F55D` | 8,213 B / `0A05B0659BB8FC2DA216BB61102EB85E3F5ACCAFDFC584E483AAE29ECDF438AA` |

- The verified `git diff --no-index` between the backup (old installed) and the new installed launcher contains only the guard hunk above (+2 lines net, +93 bytes). No other code changed.
- `runtime\webview2` is absent under the installed tree, so with the guard the launcher no longer points `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` at a non-existent folder, and the shell resolves the system WebView2 runtime instead (see Step 7).

## Step 5: manifest entry + aggregate

File: `C:\p16\localappdata9\Programs\ApplyMate\payload-manifest.json`

| Item | Before | After |
|---|---|---|
| Manifest file | 2,412,876 B / `3BC7D8EF734236D278DB73BBA36372F541D3BF1361076D5F5654ED28875A6E46` | 2,412,876 B / `A337BE096BDBBAD2C1D79F8ECB83BF1BBADDAEE9660FD69E438AEB2B4979DAA2` |
| `ApplyMate-launch.ps1` entry | size 8120 / `ff1dcad761a99fbc4c7f259da82fc60c76ddaa81f967df33ab748b68c2e1f55d` | size 8213 / `0a05b0659bb8fc2da216bb61102eb85e3f5accafdfc584e483aae29ecdf438aa` |
| `aggregate_sha256` | `b32437ed993a4409211eb01380840ccbab4c5a55de04aafdd726e3d6bdf11d40` | `df000be29f7ab23848926b9bcfd0fc11cc4dbc3151d92910199e2e71ef696d40` |

- The update was surgical (text replacement of only the entry `sha256`/`size` and the aggregate value, CRLF formatting preserved); a reverse-substitution check proved no other manifest text changed. File count remains 11,551.
- **Full verify (entries + aggregate): PASS** — 11,551 entries, 0 missing, 0 size mismatches, 0 hash mismatches, sorted and unique, aggregate declared = computed, total payload bytes 892,786,206 (= previous 892,786,113 + 93). Result saved at `C:\Users\Admin\AppData\Local\Temp\opencode\webview2-guard\full-verify.json`.
- Note: the strict directory sweep in `payload_manifest.verify()` additionally reports pre-existing *unmanifested extras* only (`Uninstall.exe` dated 2026-12-10 and 252 `__pycache__\*.pyc` files created 2026-12-13 11:51/13:44, all before this task). No manifested entry is missing or mismatched. These extras predate and are unrelated to this change; they were not touched.

## Step 6: `-NoShell` service start, health, log

- Launcher invoked at 16:23:42 as `powershell -NoProfile -ExecutionPolicy Bypass -File ApplyMate-launch.ps1 -NoShell` (hidden window, stdout/stderr redirected to temp files).
- `startup-status.json` updated 16:23:52 with every component `RUNNING`: `runtime_manager` (control pipe ready), `mariadb` (10.11.20-MariaDB on 127.0.0.1:3313), `laravel_api` (healthy on 127.0.0.1:8080), `python_worker` (healthy on 127.0.0.1:8100), `frontend` (http://127.0.0.1:8080/).
- Listeners at final snapshot: 3313 (PID 16840), 8080 (PID 8748), 8100 (PID 16468); 3314 free; XAMPP mysqld still listening on 3306 (PID 6732, untouched).
- Health `http://127.0.0.1:8080/api/v1/health` → HTTP 200, body prefix:
  `{"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy","timestamp":"2026-12-13T10:39:31+00:00"}`
- Health `http://127.0.0.1:8100/health` → HTTP 200, body prefix:
  `{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":939}`
- `laravel.log` delta since the pre-launch baseline (8,227,590 B / 30,055 lines, mtime 13:22:30): **0 new lines, 0 new fatal/CRITICAL** at every check (16:32, 16:35, 16:39).
- **Exit-code caveat (*):** the numeric exit code was not directly captured. The outer `Start-Process -Wait` wrapper (PID 14472) remained blocked because the long-running descendant services inherited its redirected stdout/stderr handles; the inner launcher PowerShell itself has exited (no `ApplyMate-launch.ps1` PowerShell process remains). Per launcher lines 158–171, a non-zero orchestrator exit would take the `exit 1` + MessageBox path, while success with `-NoShell` reaches `exit 0`; the observed state (all RUNNING, healthy, no MessageBox, inner process gone) is consistent only with the success path, so the effective exit code is **0 (inferred)**. No process was force-killed to retrieve the number, and the wrapper was left as-is.

## Step 7: WebView2 child of the shell

- Method note: `-NoShell` returns at launcher line 170, before `Start-Process … ApplyMate.exe` at line 173, so no shell (and therefore no WebView2 child) can exist from that invocation by design. The shell was therefore launched directly (`ApplyMate.exe`, working directory = install root) with the launcher-equivalent process environment: `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` unset (folder absent → guard leaves it untouched), `PLAYWRIGHT_BROWSERS_PATH=<root>\runtime\chromium`, `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1`, `APPLYMATE_USER_DATA_ROOT`, `APPLYMATE_STATE_DIR`.
- `ApplyMate.exe` PID **17276** started 16:33:13, visible Tauri window titled “ApplyMate”, responding.
- Direct WebView2 child: **1** — `msedgewebview2.exe` PID **14424**, parent PID 17276, created 16:34:13 (about 60 s after shell start; an initial 45 s poll therefore saw 0), path `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.61\msedgewebview2.exe`, `--webview-exe-name=ApplyMate.exe`, user-data-dir `…\com.applymate.desktop\EBWebView`. Full ApplyMate WebView2 tree: **6** processes (browser + crashpad-handler + gpu-process + 2 utility + renderer).
- The shell's PE machine type (x64) matches the WebView2 runtime (x64), and the system runtime 158.0.4370.61 is registered. `EBWebView\Last Version` reads `158.0.4370.61`.
- Window screenshot (`C:\Users\Admin\AppData\Local\Temp\opencode\webview2-guard\applymate-window-printwindow.png`) shows the rendered ApplyMate UI (Source Library page), confirming the WebView2 content actually loaded.
- No ApplyMate/WebView2 application-error events were recorded around the launch.

## Final state and git

- Still running at final snapshot (16:39–16:40): RuntimeManager PID 4820, MariaDB PID 16840 (3313), php PID 8748 (8080), worker python PID 16468 (8100), `ApplyMate.exe` PID 17276, WebView2 browser PID 14424 (+5 tree processes). XAMPP mysqld PID 6732 (3306) untouched.
- Changes made (only the approved set):
  1. `installer/src/applymate-launch.ps1` — guard (lines 139–141).
  2. `installer/src/tests/test_packaging.py` — one related test added (line 130).
  3. `C:\p16\localappdata9\Programs\ApplyMate\ApplyMate-launch.ps1` — deployed copy (SHA matches repo).
  4. `C:\p16\localappdata9\Programs\ApplyMate\payload-manifest.json` — one entry + aggregate only.
  5. This report (untracked).
  6. Backup copies under `C:\p16-prepatch-webview2-20261213-161731\` (outside the install tree).
  Normal runtime artefacts of the running app (pids/status/helper logs, EBWebView profile) were written by the app itself; no real user data, database, DPAPI secret, token, or `.env` was edited or displayed.
- Git: HEAD unchanged at `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`; staged 0; porcelain count 258 both before and after writing this report (this file lands inside the already-untracked `final-completion` directory, so the collapsed untracked-directory entry count is unchanged; a pathspec status shows it as `?? project-management/security-reports/final-completion/WEBVIEW2-GUARD-REPORT.md`. The launcher and test files were likewise already untracked). No `git add`/`commit`/`push`/`stash`/`checkout` was performed.
- This report file's own SHA-256 and byte size are recorded in the completion message accompanying this file (the file cannot contain its own hash).
