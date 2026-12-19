# Production — First-Run Runtime Provisioning (Stage E)

## Scope

Verify a clean installation initializes its local runtime using the existing
Runtime Manager design, without touching protected resources.

## Acceptance environment

- Root: `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-20261127-01\`
- Install root: `<root>\install` (fresh disposable NSIS install)
- User data root: `<root>\userdata` (separate disposable state)
- MariaDB port 3313 verified free before use; 3306 never accessed.

## Commands executed

```powershell
# Preflight before provisioning (expected to fail on an empty install)
applymate-runtime-manager.exe first-run --install-root <root>\install \
  --user-data-root <root>\userdata --state-dir <root>\userdata\state
# exit 4 / 6 — expected

# Provisioning (explicit --execute opt-in, generated valid my.ini at
# <userdata>\mariadb\my.ini with approved port 3313)
applymate-runtime-manager.exe first-run --install-root <root>\install \
  --user-data-root <root>\userdata --state-dir <root>\userdata\state --execute
# exit 0
```

## Actual result

```
first-run mode=execute result=execution_completed
state=initialization_completed state_class=already_provisioned
datadir=initialized blocker=none state_provision=true initializer=true
init_diag: mariadb-install-db.exe exe_sha256=736EF1E3…
child_exit=0 normal_exit=true final_validation=datadir_verified
```

- MariaDB datadir initialized under `<userdata>\database` (ibdata1, logs,
  system tables present).
- Provisioned state files created in `<userdata>\state`.
- Re-running preflight returns `state_conflict / already_provisioned`
  (exit 5) — first-run refuses to re-provision, preventing duplicate setup.
- No service remained listening on port 3313 after provisioning (init only).

## Acceptance verdict

**PASS WITH ACCEPTED LIMITATIONS** — first-run provisioning and datadir
initialization are proven live. Full backend/queue/worker/scheduler startup on
the installed payload was not executed in this pass.

## Next stage

Stage F — uninstall and user-data preservation.

---

## Addendum 2026-11-29 — first-run against the MSVCFresh-02 installation

### Environment

- Install root: `<root>\install-msvc` (fresh NSIS install, Stage D)
- User data root A: `<root>\userdata-msvc` (state dir `\state`)
- User data root B: `<root>\userdata-msvc2` (state dir = user data root; used for
  the Stage G runtime because `provision-mariadb-identity` requires
  `state_dir == user_data_root`)
- MariaDB port 3313 verified free (0 listeners) before each run; port 3306 never
  contacted.

### Preflight (read-only, before initialization)

`
first-run --install-root <install> --user-data-root <ud> --state-dir <state>
exit 6
result=preflight_blocked stage=datadir_eligibility code=mariadb_init_datadir_unavailable
`

Expected: the configured `datadir` did not exist yet, so the preflight refused.

### Provisioning (explicit `--execute`)

`
first-run --install-root <install> --user-data-root <ud> --state-dir <state> --execute
exit 0
result=execution_completed state=initialization_completed state_class=already_provisioned
datadir=initialized blocker=none state_provision=true initializer=true
init_diag: mariadb-install-db.exe exe_sha256=736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4
           child_exit=0 normal_exit=true final_validation=datadir_verified
`

Observed for both `userdata-msvc` (state subdirectory) and `userdata-msvc2`
(state = user-data root).

- Datadir contents: 201 files, including `ibdata1`, `mysql`,
  `performance_schema`, `aria_log_control`.
- State files created: `control.token` (structured `v=1` record),
  `install.id`, `runtime.json`, `helper.log`.
- `identity=record_deferred`: first-run initializes the datadir only; the
  MariaDB identity record and credentials are provisioned by the separate
  Runtime Manager provisioning commands (Stage G).

### Duplicate initialization protection

`
first-run ... --execute   (second run)
exit 5
result=state_conflict state=already_provisioned blocker=datadir_eligibility
`

No re-initialization, no data overwrite.

### Operational note (product behaviour, not a defect in this stage)

If `my.ini` names a datadir that does not exist, first-run blocks with
`mariadb_init_datadir_unavailable`; an empty directory must exist first. This is
consistent with `mariadb_init::classify_data_dir` requiring `is_dir`.

### Verdict (this addendum)

**PASS** — first-run provisioning, datadir initialization and duplicate
protection are proven live against the MSVCFresh-02 installation.
