# ApplyMate Payload Sync Report

**Date:** 2026-12-13
**Mode:** Approved installed payload sync plus one `-NoShell` startup smoke test.
**Repo root:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Installed root:** `C:\p16\localappdata9\Programs\ApplyMate`
**Report:** `project-management/security-reports/final-completion/PAYLOAD-SYNC-REPORT.md` (untracked)
**Overall result:** **SYNC PASS / STARTUP FAIL**

> Scope: only the approved 68 files were copied. No installed file was deleted. The 50 installed-only frontend assets were preserved. `ApplyMate.exe`, `Uninstall.exe`, `version.txt`, tests/scratch/dotfiles/sqlite/.env, vendor/node_modules, storage/bootstrap cache, and the four previously deployed files were excluded. No `.env` or secret content was read or printed.

---

## 1. Executive summary

| Item | Result |
|---|---|
| Preconditions | **PASS** |
| Planned files | **68** (67 backend + 1 worker) |
| New / overwrite | **54 / 14** |
| Copied and post-verified | **68 / 68** (0 mismatch) |
| Manifest entries | **11,497 -> 11,551** (+54) |
| Manifest aggregate | `945fcff5b2ab41c1e95256fb2f51be6bd1adb4f6c51c1e782a2a8a1fb67bf4b9` -> `41ea81a90b60e84320e4352e789e2919b8cb6981a9049a6595877a7c3a5ca970` |
| Manifest SHA-256 | `DD7B265601D1009B1962446F04F31903A448ABB26C82C33BFC18076B726FAEEB` -> `FCAECCB7A6609B0AB572E5B9FAFC42E319F803BD10DCD8B6D9B9D6804FCD8CCB` |
| Manifest full verify | **PASS** (11,551 entries, 0 missing, 0 size/hash mismatch) |
| Startup smoke test | **FAIL** (`laravel_readiness_timeout`) |
| Health 8080 | No connection; no HTTP body |
| Health 8100 | No connection; no HTTP body |
| Git HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| Git porcelain | **258** (unchanged; `project-management/` is one untracked directory) |
| Installed files deleted | **0** |
| Rollback / stop / force | **None** |

The payload sync itself succeeded and all in-scope content differences were resolved. The startup test failed on a separate runtime issue: the packaged PHP has no `php.ini`, and the orchestrator enables only `mbstring`, not `pdo_mysql`. Laravel's database cache access therefore fails with `could not find driver`.

---

## 2. Preconditions

| Check | Required | Observed | Result |
|---|---|---|---|
| Git HEAD | `c4231ed` | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| Git porcelain | 258 | 258 | PASS |
| Git staged | 0 | 0 | PASS |
| Target PIDs | 4952, 6036, 8288, 9044, 10556 absent | all absent | PASS |
| Ports | 3313, 3314, 8080, 8100 free | all free | PASS |
| XAMPP MariaDB (3306) | must not be touched | 3306 free; no `mysqld.exe` observed | PASS |
| Base backup | `C:\p16-backup-20261213-113306` exists | exists | PASS |
| Installed backend | `app\backend` exists | exists | PASS |
| Installed worker | `app\worker` exists | exists | PASS |
| Installed manifest | `payload-manifest.json` exists | 2,402,348 B | PASS |

No process was started before the approved launcher step. No XAMPP service was started, stopped, or restarted.

---

## 3. Pre-sync backup

- **Backup path:** `C:\p16-presync-20261213-131829`
- **Pre-images:** 14 files that were overwritten, plus `payload-manifest.json`.
- **Planned list:** `PLANNED-FILES.tsv` (68 rows, includes repo/installed paths and pre/post SHA columns).
- **SHA records:** `BACKUP-SHA256.tsv`.
- **Metadata:** `BACKUP-META.json`.
- **Verification:** each copied pre-image SHA matched the pre-sync plan, and the manifest backup SHA matched the live manifest. Result: **PASS**.
- **Deletion/modification of existing backups:** none.

Manifest state before sync:

| Field | Value |
|---|---|
| Entries | 11,497 |
| File count | 11,497 |
| Bytes | 2,402,348 |
| SHA-256 | `DD7B265601D1009B1962446F04F31903A448ABB26C82C33BFC18076B726FAEEB` |
| Aggregate | `945fcff5b2ab41c1e95256fb2f51be6bd1adb4f6c51c1e782a2a8a1fb67bf4b9` |

The 14 pre-images are the 14 `OVERWRITE` rows in section 4. The 54 `NEW` rows had no pre-image.

---

## 4. Planned and copied files

### 4.1 Counts

| Category | Backend | Worker | Total |
|---|---:|---:|---:|
| Planned | 67 | 1 | **68** |
| New | 54 | 0 | **54** |
| Overwrite | 13 | 1 | **14** |
| Copied | 67 | 1 | **68** |
| Post-copy SHA mismatch | 0 | 0 | **0** |

The 54 new backend files are 4 source/config files plus 50 build assets. The 13 backend overwrites are 11 source/config/data files plus 2 build metadata files (`index.html`, `manifest.json`).

### 4.2 Backend overwrites (13)

| Action | Path (relative to installed root) | Bytes | Post SHA-256 | Pre SHA-256 |
|---|---|---:|---|---|
| OVERWRITE | `app/backend/app/Console/Commands/CreateAdminUser.php` | 5,237 | `9849cba5fc6cc6bd194e42d66de5f15eeea82e0c816e97be1c3d4d57b513d130` | `934a9cc47c286d4b1be74744954a01e4979d82a34ce69a121aae0f6b55aed097` |
| OVERWRITE | `app/backend/app/Http/Controllers/Api/V1/ApplicationController.php` | 8,441 | `1c02b2d973c8ea57709d5887935b179ac341d93af74070ae5ec6ebcf98b9b56b` | `9c6b41927e65d007a6d4c06eca3598eb097f999452876715b37440690610a2a4` |
| OVERWRITE | `app/backend/app/Http/Controllers/Api/V1/JobController.php` | 23,387 | `11c732aeb2e44effc6e095ba8cf246338413779e16b465dfc0126fa3ad2e37e2` | `f59e6433fe1e038c430b3dab1c95ea093fa3c6c289b7a7da634f98b01b664a1f` |
| OVERWRITE | `app/backend/app/Models/Application.php` | 1,572 | `2ace190909eca10642b736396c3a21e6d9917dacc3a02a3c2a3f5c26f9e68fbb` | `408baa075471d606de2a8e906c7114a8682b4870d49da4402e63f7d4127cb6c7` |
| OVERWRITE | `app/backend/app/Models/JobListing.php` | 6,111 | `80505c1f799165731f67d7fb2be965548b61af91615e8d92d8cbb3edbaa23897` | `2259115b644c06012d0fd9df5ee1d754abdccbe9be0f5483137fe219c6023b99` |
| OVERWRITE | `app/backend/app/Providers/AppServiceProvider.php` | 1,924 | `63fff6e68ec765ded496b61711c5a5d57779a77118a0db14995e9989e7269237` | `e61a21e255a436d245ebc9cf0362c5b02ef9751f4196b00060780f17a3707a10` |
| OVERWRITE | `app/backend/app/Services/BackupService.php` | 22,407 | `6d29085d83fbcc9e45e22440939e146f1e168e6fd038905d5f02306c3e712ba3` | `d6a11a68c627a90a1b48700a900da0d8b438198086c4a924cde2ff67d46e1f1c` |
| OVERWRITE | `app/backend/app/Support/RuntimeActivity.php` | 15,496 | `f45544e4ce247f4d0638a2133549c7963b7a0684fcbcf07c93ccb678b0312c7b` | `d83c579276e539a23f2fd6cf42ecdb13ee679ad1bf7bcf4ca1fbacbad4c9dbfc` |
| OVERWRITE | `app/backend/config/backup.php` | 2,541 | `3a5f6f2bc6d2099e5b26de4424201ec966e8cfd62b6c7803f1643efb0f7ae2cb` | `235ec0f90d284e71aede2cd8648549a0fc46b26b0d1ad2e98b8075f15e410b17` |
| OVERWRITE | `app/backend/database/seeders/DatabaseSeeder.php` | 799 | `d62bcddb13bb2ae3fb17d92e63603408b234750de04d3750bd0dd40be9f2bc55` | `03b392bf45ef0e52d2fa3dba22e33f8c1a66f50e94546b1815b72d07b56ad9b6` |
| OVERWRITE | `app/backend/public/build/index.html` | 525 | `affa23d4db866318a6da9daa7de15c43334df43652b9091cbba6bce6e2bdf257` | `370fc2365b4f8d8fffe4591fa7a126927b7f2b650df03b86eb1ed366094e094c` |
| OVERWRITE | `app/backend/public/build/manifest.json` | 15,996 | `60febd2e95a887dfe952b757fa0a9ebe4ee952999ea01e69553ce6acc7ae1a59` | `1a939b1ac2006bade4538b66a81a29a4b5c5ce654864110a813cac4bccdba3d6` |
| OVERWRITE | `app/backend/routes/api.php` | 26,257 | `12311484b82eda9788b5f14c1d7fe90617d0e9eba9ebed036cc19c09c13d3f02` | `d76577c0aa1b5f5c516abf8455cec64939e7d6f23bf14665b9895bb0c17cea43` |

### 4.3 Backend new files (4)

| Action | Path (relative to installed root) | Bytes | Post SHA-256 | Pre SHA-256 |
|---|---|---:|---|---|
| NEW | `app/backend/app/Http/Resources/JobResource.php` | 1,079 | `ddd1d5d94ad07ee1b78be1bdf3a38456880aefac286423378acac0f487d0e851` | - |
| NEW | `app/backend/config/rate_limits.php` | 932 | `19f1ec763a93945e570a96ae42b4b906b08aeb2e513e1daf73c60e499a91139d` | - |
| NEW | `app/backend/database/migrations/2026_12_11_100001_add_soft_deletes_to_jobs_and_applications.php` | 1,465 | `88df028e5e74872e959d3cadb5b3817f3b6a9ecb06e6d101827d63fae7391511` | - |
| NEW | `app/backend/database/seeders/RolesAndPermissionsSeeder.php` | 1,591 | `140dce78fa74301d6e2f8b965601971f63d455e33d4de2ec77698049bc3ba35f` | - |

### 4.4 Worker overwrite (1)

| Action | Path (relative to installed root) | Bytes | Post SHA-256 | Pre SHA-256 |
|---|---|---:|---|---|
| OVERWRITE | `app/worker/main.py` | 26,862 | `ba4362edf93ef86b6485343713ea99a3c61f7cb4cf8be24438c6e1ca0ade659f` | `199c4ac3bf60ab111cd164ad2d205db73e17c2eb0cde80b68d21e03c364bc051` |

### 4.5 New build assets (50)

| Path (relative to installed root) | Bytes | SHA-256 |
|---|---:|---|
| `app/backend/public/build/assets/AdminDashboard-CWuC6FDo.js` | 4,511 | `046df4fcac0abb3e996a304d3eac973d60ab2e67432b1b1500e5a5b2bbb6648b` |
| `app/backend/public/build/assets/AdminRoles-DxFT3n-4.js` | 5,793 | `aa8262619813f06c8565fc110279f78226d60a770ad3f8fa9729d6f7bfeb0d60` |
| `app/backend/public/build/assets/AiSettings-BUmMyXWR.js` | 12,364 | `47f1ebb1e97b8210c992194a10704965b58be16dc8814ff32856693101cac638` |
| `app/backend/public/build/assets/Analytics-DRCFUTt3.js` | 7,215 | `0eafe22cb3674572ac47a50be50457a8f0f34c88f69ef112773512f2b5782779` |
| `app/backend/public/build/assets/Applications-B3XqPYf7.js` | 40,254 | `55aeeb8999b759cfa353ee9a8e32e0d2f61f2f1d5eb6d774b36cb590d2b9097a` |
| `app/backend/public/build/assets/AuthLayout-a4KU9TCK.js` | 820 | `67ae02f1cce59e627b66d1ddff2bdc5a7ad16df45941637dc833307fc6fe91a6` |
| `app/backend/public/build/assets/BackupRestore-1nADheNV.js` | 11,015 | `4e66fe49e58d18763e182f676a33f2b5d4c03a537b36e3ba616f4895e7db6d8c` |
| `app/backend/public/build/assets/BrowserAutomation-CbkTKLHy.js` | 4,313 | `e4f2884d66ddd3a16bb37152c8acea0ef5ddc101cbd6093f876a56356d3fcf41` |
| `app/backend/public/build/assets/Dashboard-BK0_2OlU.js` | 6,843 | `b7a114d66dd2898aa9a725e9edba820e4143f5407085534a0b1add6a65b417d5` |
| `app/backend/public/build/assets/EmailMonitoring-C6fwRg4A.js` | 8,250 | `ee135e4aa5cbc71a5926d1c6404b4c452fc8186dc180ddb4d0eb66dd00613bb9` |
| `app/backend/public/build/assets/Forbidden-DkY3kUzT.js` | 934 | `3a1d612e77e3fd225d203a03e0b24a8dc50c65baf55c37ccfb477472bc694653` |
| `app/backend/public/build/assets/JobDetails-C9bua7Hx.js` | 56,938 | `1f0684171c129ec8634ca5f929cac637b485bb90bdc0b3fe63b65471e282af27` |
| `app/backend/public/build/assets/JobSources-ByS4TVKe.js` | 15,437 | `2451492dbb5e43806761aaf8d1c218b7edd594b57b99e78ec30cba3adee52379` |
| `app/backend/public/build/assets/Jobs-D8nEnp7W.css` | 664 | `da9d647747749d4535b2637cf0663a70c399185b178432d6b637fee03ed72a36` |
| `app/backend/public/build/assets/Jobs-Dzosv-cA.js` | 54,404 | `df9072646324c7c05b07d9936aeaee92edc7b3450aabfa99b7517b7817c990b8` |
| `app/backend/public/build/assets/Login-BAAHDzgn.js` | 4,390 | `f52079fdcba08953f37df020abaa4a2951dcb1d8b40b2acc4e208d42fb630a90` |
| `app/backend/public/build/assets/NotFound-CecxG1AK.js` | 921 | `71a065bf6d28be2de1cd6a37877e0226e060ffa6c9527372221a13258c3b93a4` |
| `app/backend/public/build/assets/Notifications-CVhpzs3u.js` | 7,447 | `f81ad42e0d7a040ded3662b3d3ecce3678b650ee5bb235d51ee1384982632687` |
| `app/backend/public/build/assets/PageHeading.vue_vue_type_script_setup_true_lang-CmVSk7EM.js` | 408 | `2f36e4d1f1bcfd134b5ec25d4511d8a69685868063f722baa38c1a2e3e5a457a` |
| `app/backend/public/build/assets/Preferences-CUI_PMs3.js` | 7,219 | `db5ec7412f7c6d6a51496944fd32824327a6761882608b0eb6b67068e9d52a72` |
| `app/backend/public/build/assets/Profile-q7JdhG19.js` | 23,583 | `f6e068be6f4003e3aaff54b8600233528f509217c907609aba8ffcb9c91934b1` |
| `app/backend/public/build/assets/Recommended-CJLA5We5.js` | 19,680 | `74692c45a5c88933730329825a03be7a2e56b37082006db3e5589b459b09fa9f` |
| `app/backend/public/build/assets/Register-pkxuiwqd.js` | 4,754 | `5bddd2d7f93afa78855654ec66e1915ab44522cc4764f944993ff1dc4170ac11` |
| `app/backend/public/build/assets/RuntimeStatus-DBnPf_3M.js` | 2,852 | `a88732a292cdf082cc00f1a3471681f5349e64657d5ef233caa8a28bd6ce9ff5` |
| `app/backend/public/build/assets/SavedJobs-Dh3_qux0.js` | 5,997 | `bf9cd52caaa31818cb68ea4951984227452293427e595793c87a8bc28db705c3` |
| `app/backend/public/build/assets/SavedSearches-NK8CBz_U.js` | 7,105 | `82a1b110905b169413d4c4997c5a6a9122be69d50114eb524301b61e0ed4a1dc` |
| `app/backend/public/build/assets/Settings-GpgHwhW3.js` | 1,877 | `ba84e4416fd516959c6709edee4634194a58ca15d47e1032db2d3e8e49078580` |
| `app/backend/public/build/assets/SourceAdapters-B8_iRfHd.js` | 4,367 | `ad6f2b41a3c5fdffd45b96e775e8c618e0735ca0dcdf9b344fe19181e4e6ffa4` |
| `app/backend/public/build/assets/SourceAdd-CZTr2fYa.js` | 4,452 | `81c6ee3f62465bab0fcf157a4b683d78daad2072e35801de7a9db04880a26de6` |
| `app/backend/public/build/assets/SourceDashboard-CFzQTwek.js` | 4,035 | `d70d1f02fed7e490db3b05f521258610c91cb29b7a50cbc86a2bd95a671144ef` |
| `app/backend/public/build/assets/SourceDetails-ConqHfRA.js` | 6,106 | `93126dfebf2a45b44a3f547401122f19488e5154470419b86dff8c6957f68e27` |
| `app/backend/public/build/assets/SourceDiscover-CoXclQ_A.js` | 4,412 | `5a5dc5c6ff216d4756458a5b36ee342d0706b57766f3bee98abc889e72983718` |
| `app/backend/public/build/assets/SourceHealth-CqDk4uIP.js` | 3,270 | `57ecd5d037348f32d16ec02b187fed9ff16b680d85c161f0b3eb59b0298c0a14` |
| `app/backend/public/build/assets/SourceImport-DSrrAfQF.js` | 5,121 | `29a70df8fa3084b2b2778c38d17be3436406fd910d8b8489440be10405802fe3` |
| `app/backend/public/build/assets/SourceIntegration-CE_2qOib.js` | 8,792 | `9206f7a0cfa6b078d2c1782dd42d5cccdb82b7c3de971531308310fd0ab3545e` |
| `app/backend/public/build/assets/SourceLibrary-DUqMUH7z.js` | 4,864 | `5e716eb4b1486c0cb7e4f370e4ceebbc3c83a9cdd93c927342386dabd4a4943d` |
| `app/backend/public/build/assets/SourceSyncHistory-Cz2xv_EQ.js` | 3,199 | `1505fd6cc610785d0b9c7a046936b630219c67e8056833883d3a6a50bd0be2fb` |
| `app/backend/public/build/assets/SourceTest-COtUZDGk.js` | 4,228 | `82424c362ce73d9cec2364dbdd5eb06f970ae3495e6f307b007299a2a9840f9e` |
| `app/backend/public/build/assets/StatCard.vue_vue_type_script_setup_true_lang-BDZBqQwd.js` | 624 | `1e194dc91e42355960e9e3f0352dacdf608a9b3487ef5698bb4d10b844ef2d91` |
| `app/backend/public/build/assets/Updates-CUpMFs0T.js` | 9,138 | `db75a717ad9efb0c626508fe92018d5096468de5e4b78148b0fbf719bf039f50` |
| `app/backend/public/build/assets/UserManagement-BWhvczH9.js` | 13,775 | `c700da1a20cfa6588cdfe8281cce5525710b98058372664789a7599849d37ea5` |
| `app/backend/public/build/assets/app-CRRTjqZU.css` | 33,792 | `067b8f5186d0ce5f15f8c1180a27580b7d2efcf6106649043e722126d14eb5cc` |
| `app/backend/public/build/assets/app-CsPxVZ0r.js` | 192,534 | `de0c06d80cf646faf34c09599a5ae572e68a6549d87dc3b804efe0c8e1e0934c` |
| `app/backend/public/build/assets/application-CbDImaJb.js` | 2,379 | `e2cba6fc694ebc1a08754758c27fcb007bc486fe1dc102ad34b28e68a2ee848b` |
| `app/backend/public/build/assets/eligibility-DlpWDKYY.js` | 286 | `1d9eca4387e2ae3a4996dc4240cb6bb4f7babed11d59d5b5ae12891ab225fbf5` |
| `app/backend/public/build/assets/index-qmLdhS9u.js` | 737 | `09ca661982bd09f91308c1726463442b008aad5174d59daf0f9dc6a00b2d4adb` |
| `app/backend/public/build/assets/job-BP8wVCeV.js` | 1,114 | `0aa47ca05e1e0c7897bb89c892e47ace6f0cb8d4cfde0fd15d8469803b856656` |
| `app/backend/public/build/assets/jobSources-DbsOgTMy.js` | 2,685 | `6ba0818dcca9765299f07c4d53b7f3d559b17d49945b311ac81c5ded3c3bdb23` |
| `app/backend/public/build/assets/profile-CHy0ParV.js` | 1,809 | `ec854d392662d141811230717907099da52e3e45fadc9f7342e81c5790b4b5ef` |
| `app/backend/public/build/assets/savedSearch-FOLolDQV.js` | 505 | `bec986dfaedda9e68f13917f66003d50c93cb545295543a0277f4adb33072795` |

### 4.6 Common build assets (5, unchanged)

| Asset | SHA-256 (repo = installed) | Status |
|---|---|---|
| `Analytics-RFe8tXkB.css` | `003221b22a3ac00f9b0a229e8e71968c71ee9f1c7c5963ded2a0bf60c89ab469` | MATCH |
| `Recommended-DaJlIZLl.css` | `df936d254e15d3890504287e2eb467c0683e185c718eeb103b346e990f7d9282` | MATCH |
| `SavedJobs-BgMKkZim.css` | `9e7c717410967ab648900ed5c6bcbc3e38cf494c8099e3bda20d3fc06d10a5c4` | MATCH |
| `SavedSearches-CVhy9u9P.css` | `924416857dbe1971171b8cfb5f32084b63d523df12e14cc32e3fe8c7dd937e56` | MATCH |
| `app-tn0RQdqM.css` | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | MATCH |

All 68 planned files were copied with `shutil.copy2`; post-copy SHA-256 and size were compared with the repo source for every file. Result: **68/68 match, 0 mismatch**.

---

## 5. Manifest update

The manifest was updated only for the 68 planned paths. Existing entries for untouched files were left unchanged. The aggregate was recomputed over all entries in sorted path order using the installer formula:

`sha256(path + NUL + sha256 + NUL)` for each entry, in sorted path order.

| Field | Before | After |
|---|---:|---:|
| Entries | 11,497 | **11,551** |
| Added entries | - | **54** |
| Updated entries | - | **14** |
| Bytes | 2,402,348 | **2,412,876** |
| SHA-256 | `DD7B265601D1009B1962446F04F31903A448ABB26C82C33BFC18076B726FAEEB` | `FCAECCB7A6609B0AB572E5B9FAFC42E319F803BD10DCD8B6D9B9D6804FCD8CCB` |
| Aggregate | `945fcff5b2ab41c1e95256fb2f51be6bd1adb4f6c51c1e782a2a8a1fb67bf4b9` | `41ea81a90b60e84320e4352e789e2919b8cb6981a9049a6595877a7c3a5ca970` |

Formatting: `json.dumps(indent=2, sort_keys=True)` with CRLF line endings, matching the installer's Windows `write_text` behavior. Before any change, re-rendering the existing manifest with this format was byte-identical to the installed file (idempotent), so there was no formatting drift.

Full verification of the updated manifest against installed bytes:

| Check | Result |
|---|---|
| Entries verified | 11,551 / 11,551 |
| Paths sorted | Yes |
| Paths unique | Yes |
| Missing files | 0 |
| Size mismatches | 0 |
| SHA-256 mismatches | 0 |
| Aggregate recomputed | Match |
| Total bytes hashed | 892,785,758 |
| Temporary manifest file left behind | No |
| **Result** | **PASS** |

This full check includes the 50 preserved installed-only build assets; they remain valid manifest entries and were not deleted.

---

## 6. Startup smoke test

**Command:**

`powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\p16\localappdata9\Programs\ApplyMate\ApplyMate-launch.ps1 -NoShell`

| Field | Value |
|---|---|
| Exit code | **1** |
| Duration | 144.2 seconds |
| Started | 2026-12-13T13:20:56.566+06:00 |
| Ended | 2026-12-13T13:23:20.747+06:00 |
| Launcher stdout file | Not created by the outer capture; exit code was captured directly |

### 6.1 Service states from `startup-status.json`

`startup-status.json`: 579 B, SHA-256 `DB30D2D064F2D99BC9940126AE8E1AE81EA4E9C2C1D379BCC6A44F85127214FB`.

| Component | State | Message |
|---|---|---|
| `runtime_manager` | RUNNING | `control pipe ready` |
| `mariadb` | RUNNING | `10.11.20-MariaDB on 127.0.0.1:3313` |
| `laravel_api` | **FAILED** | `laravel_readiness_timeout` |
| `python_worker` | **FAILED** | `blocked by laravel_api` |
| `frontend` | **FAILED** | `blocked by laravel_api` |

No process/port was listening at the final check. The `runtime_manager` and `mariadb` RUNNING entries are stale relative to the observed process table; the status file was not modified by this task.

### 6.2 Health endpoints

| URL | Result | Body |
|---|---|---|
| `http://127.0.0.1:8080/api/v1/health` | Connection failed | **N/A** - no HTTP response or body |
| `http://127.0.0.1:8100/health` | Connection failed | **N/A** - no HTTP response or body |

### 6.3 Bootstrap cache

`app\backend\bootstrap\cache` is absent. Therefore `packages.php` and `services.php` are absent. This check is **FAIL**.

### 6.4 Laravel log

Baseline was 3,641,070 B and 13,735 lines. Final was 8,227,590 B and 30,055 lines. The new portion is 16,320 lines.

| Metric | Baseline | New portion | Total |
|---|---:|---:|---:|
| `.ERROR` | 287 | **120** | 407 |
| `Fatal error` | 0 | **0** | 0 |
| `Rate limiter` | 106 | **0** | 106 |
| `mb_split` | 140 | **0** | 140 |

All 120 new `.ERROR` entries have the same top-level message:

`could not find driver (Connection: mysql, Host: 127.0.0.1, Port: 3313, Database: applymate, SQL: select * from cache ...)`

The new portion contains **0** `Rate limiter` errors and **0** `mb_split` errors, so the previously observed rate-limiter and mbstring failures did not recur.

### 6.5 Root cause

- The installed PHP runtime has **no `runtime\php\php.ini`**.
- Direct `php.exe -m` loads the built-in modules (including PDO and mysqlnd) but not `pdo_mysql` or `mbstring`.
- The orchestrator's PHP server command (installed `runtime_orchestrator.py` lines 761-764) passes `-d extension_dir=...` and `-d extension=mbstring`, but not `-d extension=pdo_mysql`.
- The migrate command (lines 697-700) has the same omission.
- `runtime\php\ext\php_pdo_mysql.dll` is present (36,864 B). A read-only check, `php.exe -d extension_dir=... -d extension=pdo_mysql -m`, loads `pdo_mysql` successfully.
- Laravel therefore cannot use the database cache; health probes keep failing until `laravel_readiness_timeout`.

This is **outside the approved sync scope**. No PHP runtime, php.ini, or orchestrator change was made.

### 6.6 Secondary observation

`helper.log` also contains repeated `app_key_pipe_connect_failed` and `pipe_connect_failed` WARN entries around the same time. These were not investigated further because the startup test stopped at the confirmed PDO blocker. They may need a separate check after PDO is enabled.

---

## 7. Post-sync payload state

A read-only re-diff with the same exclusions as `PAYLOAD-DIFF.md`:

| Area | Repo | Installed | Only repo | Only installed | Content diff | Total discrepancy |
|---|---:|---:|---:|---:|---:|---:|
| Backend | 496 | 427 | **119** | **50** | **0** | **169** |
| Worker | 12 | 6 | **6** | **0** | **0** | **6** |
| Root payload | - | - | 0 | 0 | **1** | **1** |
| **Total** | | | **125** | **50** | **1** | **176** |

Interpretation:

- **Backend content diff is 0.** All 13 previously different backend files now match the repo.
- The 50 installed-only backend files are all `public/build/assets/*`; they were intentionally preserved and not deleted.
- The 119 repo-only backend files are dev/test/meta files outside the sync scope.
- The 6 repo-only worker files are `.env.example`, `.gitignore`, `.python-version`, `README.md`, `docs/health-ready-token.md`, and `test_control.py`.
- The one root difference is `ApplyMate.exe`, which was excluded from this sync.
- Build assets: installed now has 105 (55 repo assets + 50 preserved installed-only assets). All 55 repo build assets are present and match. The repo `index.html` and `manifest.json` are now installed.

No installed file was deleted. Backend file count increased 373 -> 427 (+54); build assets increased 55 -> 105 (+50); worker remained 6 (one overwrite).

---

## 8. Safety and final state

| Prohibition | Status |
|---|---|
| Force kill / `taskkill /F` / `Stop-Process -Force` | Not used |
| XAMPP `mysqld` stop or restart | Not touched; 3306 free; no `mysqld.exe` observed |
| Real `%APPDATA%\ApplyMate` data, database, DPAPI secret, token, or `.env` deletion/edit | Not performed; no secret read or printed |
| Backup deletion or modification | Not performed |
| `git add`, `commit`, `push`, `stash`, `checkout` | Not run |
| Production installer | Not run |
| Installed file deletion | None |
| Rollback | None |

Final process/port snapshot:

- PIDs 4952, 6036, 8288, 9044, 10556: **all absent**.
- Ports 3313, 3314, 8080, 8100, 3306: **all free**.
- No ApplyMate/PHP/worker process started by this task remains.
- The launcher exited on its own after the readiness timeout; no stop command was issued by this task.

Backups intact:

- `C:\p16-backup-20261213-113306`
- `C:\p16-prepatch-20261213-121907`
- `C:\p16-prepatch-orch-20261213-124603`
- `C:\p16-presync-20261213-131829`

Git state:

| Check | Value |
|---|---|
| HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| Porcelain before this report | 258 |
| Porcelain after this report | 258 |
| Note | `project-management/` is an untracked directory, so adding this report does not increment the porcelain count |
| Staged | 0 |
| Report status | `??` untracked |
| Git mutation | None |

---

## 9. Next required action (not performed)

To pass startup, the next change must enable PDO MySQL in the PHP server and migrate commands, for example by adding `-d extension=pdo_mysql` alongside the existing `-d extension=mbstring` in both orchestrator invocations. The DLL already loads when that flag is supplied.

That change is outside the approved sync scope and was not applied. After approval, the orchestrator would need to be deployed, its manifest entry and aggregate updated, and the `-NoShell` smoke test repeated. The `helper.log` app-key/pipe warnings should be checked separately if they persist after the PDO fix.

---

**Report generated read-only after the approved sync. No further application file was copied, modified, or deleted.**
