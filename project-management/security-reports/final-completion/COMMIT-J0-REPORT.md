# COMMIT-J0 Report — .gitignore Hardening (`__pycache__/`, `*.pyc`)

- **তারিখ:** 2026-12-13 (Asia/Dhaka)
- **Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
- **ফলাফল: PASS** — শুধু `.gitignore`-এ ২টি নিয়ম যোগ করে একটি commit করা হয়েছে। অন্য কোনো ফাইল stage/commit হয়নি।

## 1. Pre-check ফল (17:07, সম্পাদনার আগে)

| পূর্বশর্ত | ফল | প্রমাণ |
|---|---|---|
| `ApplyMate.exe` ও `ApplyMate.RuntimeManager.exe` নেই | ✅ PASS | `APPLYMATE_NONE` (server restart-এর পর প্রসেসগুলো আর নেই; এই task-এ কোনো process শুরু/বন্ধ করা হয়নি) |
| mysqld (3313), php (8080), python (8100) নেই | ✅ PASS | installed-tree থেকে কোনো service process নেই (`SVC_INSTALLED_COUNT=0`) |
| Ports 3313, 8080, 8100 free | ✅ PASS | তিনটিই FREE |
| XAMPP mysqld (3306) | ✅ পর্যবেক্ষণ মাত্র | 3306 LISTEN PID 8568 (server restart-এ PID বদলেছে) — স্পর্শ করা হয়নি |
| HEAD `c4231ed…` | ✅ PASS | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| Staged 0 | ✅ PASS | — |
| Porcelain 258 | ✅ PASS | — |
| `.gitignore`-এ `__pycache__` ও `*.pyc` এখনো নেই | ✅ PASS (অনুপস্থিত) | নিয়ম দুটি যোগের আগে ছিল না; `.gitignore` ছিল 473 B / clean |
| Git identity | ✅ | `hmForkan786` |

আগের প্রচেষ্টা থেকে জানা ছিল: `*.exe`, `*.tsbuildinfo`, `*.sqlite` ইতিমধ্যে `.gitignore` lines 26–28-এ আছে — তাই এই commit-এ শুধু অনুপস্থিত ২টি নিয়ম যোগ হয়েছে।

## 2. যোগ করা নিয়ম ও ignore সংখ্যা

`.gitignore` শেষে (lines 33–34) যোগ:

```
__pycache__/
*.pyc
```

যাচাই (`git check-ignore -v`, সম্পাদনার পর):

- নমুনা: `__pycache__/probe.txt` → `.gitignore:33:__pycache__/`; `foo/bar.pyc` → `.gitignore:34:*.pyc`; বাস্তব পথ `installer/src/tests/__pycache__/test_packaging.cpython-314.pyc` ও `installer/src/packaging/__pycache__/allowlist.cpython-314.pyc` → line 33 `__pycache__/`।
- সংখ্যা: সম্পাদনার আগের untracked তালিকা (1,005) থেকে নতুন করে **19টি ফাইল** ignore হয়েছে (others 1,005 → 986)। 19টির সবগুলোই `__pycache__/`-এর ভেতরে এবং একইসাথে `*.pyc`-এর সাথে মেলে (`installer/src/packaging/__pycache__/` 9টি + `installer/src/tests/__pycache__/` 10টি, সব `.pyc`)। `git check-ignore -v --stdin` দিয়ে পুরো আগের তালিকা চালালে মোট 19টি path reported হয় (pattern `__pycache__/` হিসেবে)।
- **ক্ষতিগ্রস্ত tracked ফাইল: নেই।** `git ls-files -i -c --exclude-standard` = **0** (সম্পাদনার পরও)।

## 3. Diff (ঠিক ২ লাইন)

```
diff --git a/.gitignore b/.gitignore
index a1e6345..088d2a4 100644
--- a/.gitignore
+++ b/.gitignore
@@ -30,3 +30,5 @@ yarn-error.log
 /bootstrap/cache/
 /project-management/builds/
 /project-management/poc/
+__pycache__/
+*.pyc
```

Staged যাচাই: `git add -- .gitignore` → `git diff --cached --stat` = `.gitignore | 2 ++ / 1 file changed, 2 insertions(+)`; `git diff --cached --name-only` = শুধু `.gitignore`।

## 4. Commit

- **নতুন commit hash:** `15b12dfab8c600d9db84930ea4c28fd6bfd93f5e`
- **Parent:** `c4231ed fix(runtime): strip Windows verbatim prefix from runtime data roots`
- **Log:** `15b12df chore(repo): ignore Python caches and bytecode`
- **Body (হুবহু, `git log -1 --format=%B` দিয়ে যাচাইকৃত):**
  ```
  chore(repo): ignore Python caches and bytecode

  Co-Authored-By: Claude Haiku 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_018HNj5VxTsz5Nto84aQDr9W
  ```
- `git show --stat HEAD`: `.gitignore | 2 ++ / 1 file changed, 2 insertions(+)` — শুধু `.gitignore`।

## 5. Commit-পরবর্তী git সংখ্যা

| মাপ | মান |
|---|---|
| HEAD | `15b12dfab8c600d9db84930ea4c28fd6bfd93f5e` |
| Porcelain (`git status --porcelain=v1` count) | **258** |
| Staged | **0** |
| `.gitignore` status | clean (আর porcelain-এ নেই) |
| Untracked others (non-ignored) | 986 (আগে 1,005; −19 নতুন ignore) |
| Tracked-ignored (`ls-files -i -c`) | 0 |

Porcelain সংখ্যা 258-এই থাকার কারণ: শুরুতে `.gitignore` ছিল clean HEAD সংস্করণ (porcelain 258-এ তার কোনো entry ছিল না); সম্পাদনায় সাময়িক ` M .gitignore` entry যোগ হয়ে 259 হতো, commit-এ তা সরিয়ে আবার 258। 19টি `.pyc` untracked collapsed directory (`installer/src/`) entry-র ভেতরে ছিল বলে সেগুলোর ignore হওয়ায় collapsed count বদলায়নি — তবে expanded others সংখ্যা 19 কমেছে। অন্যান্য porcelain entry অপরিবর্তিত।

## 6. নিষেধ পালন

- `git add -A` নয় — শুধু `git add -- .gitignore`।
- কোনো ফাইল মোছা হয়নি; `git push/stash/checkout/reset` কিছুই চালানো হয়নি।
- কোনো ApplyMate process শুরু/বন্ধ করা হয়নি; `C:\p16` ও backup স্পর্শ করা হয়নি; কোনো secret প্রদর্শন করা হয়নি।
- এই রিপোর্টটি untracked, commit-এর অংশ নয়।

---
*এই রিপোর্টের নিজের SHA-256 ও byte size completion message-এ দেওয়া হয়েছে।*
