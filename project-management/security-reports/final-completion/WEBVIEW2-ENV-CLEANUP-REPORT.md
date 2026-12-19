# WEBVIEW2 Environment Cleanup Report — User Scope Variable Removed

- **তারিখ:** 2026-12-13 (Asia/Dhaka)
- **Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
- **ফলাফল: PASS** — শুধু User-scope `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` মোছা হয়েছে; আর কিছু পরিবর্তন হয়নি।

## 1. পূর্বশর্ত যাচাই

| পূর্বশর্ত | ফল | প্রমাণ |
|---|---|---|
| User মান হুবহু প্রত্যাশিত | ✅ PASS | `[Environment]::GetEnvironmentVariable('WEBVIEW2_BROWSER_EXECUTABLE_FOLDER','User')` = `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\SetupMetrics` |
| ApplyMate process নেই | ✅ PASS | কোনো `ApplyMate*` process ছিল না |
| Ports 3313, 8080, 8100 free | ✅ PASS | তিনটিই FREE |
| HEAD / porcelain (তথ্যের জন্য) | ✅ | HEAD `3066680f13b32ff1f73ccf34f4854eaddad4d2a8`, porcelain 78 |

## 2. মোছার আগের অবস্থা

| Scope | মান |
|---|---|
| User | `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\SetupMetrics` |
| Machine | সেট ছিল না (null) |
| Process (সেই PowerShell session) | User মানটি উত্তরাধিকারসূত্রে পাওয়া (`SetupMetrics` path) |

## 3. Backup

- **Path:** `project-management\security-reports\final-completion\webview2-env-backup.txt`
- **বিষয়বস্তু (শুধু scope ও মান, অন্য কিছু নয়):**
  ```
  Scope: User
  WEBVIEW2_BROWSER_EXECUTABLE_FOLDER=C:\Program Files (x86)\Microsoft\EdgeWebView\Application\SetupMetrics
  ```
- মোছার ঠিক আগে backup ফাইলের মান পুনঃপড়ে যাচাই করা হয়েছে।

## 4. মোছা

হুবহু অনুমোদিত কলটি চালানো হয়েছে (কোনো registry editor/manual registry পরিবর্তন নয় — এই API-ই User-scope variable মোছার প্রক্রিয়া):

```powershell
[Environment]::SetEnvironmentVariable('WEBVIEW2_BROWSER_EXECUTABLE_FOLDER', $null, 'User')
```

## 5. মোছার পরের অবস্থা (একই session-এ যাচাই)

| Scope | ফল |
|---|---|
| User | **মুছে গেছে** (null); User scope-এ অবশিষ্ট `WEBVIEW2_*` key সংখ্যা **0** |
| Machine | আগের মতোই null (অপরিবর্তিত) |
| Process (এই session) | পুরনো মানটি এখনো দেখা যায় — এটি এই session-এর উত্তরাধিকারসূত্রে পাওয়া copy এবং **স্থায়ী নয়**; নতুন session/process-এ User মান থেকে এটি আর আসবে না |

## 6. Git সংখ্যা

| মাপ | মান |
|---|---|
| HEAD | `3066680f13b32ff1f73ccf34f4854eaddad4d2a8` (অপরিবর্তিত) |
| Porcelain (`git status --porcelain=v1` count) | **78** (backup ও এই রিপোর্ট already-untracked `final-completion` directory-তে, collapsed count অপরিবর্তিত) |
| Git mutations | কোনো `add/commit/push/stash/checkout/reset` নয় — HEAD আগের মতোই |

## 7. নিষেধ পালন

- Machine scope বা অন্য কোনো env var পরিবর্তন করা হয়নি।
- Launcher, installed কোড, payload, manifest, shortcut পরিবর্তন হয়নি; manual registry পরিবর্তন হয়নি (শুধু অনুমোদিত API কল)।
- কোনো ApplyMate/service শুরু/বন্ধ করা হয়নি; XAMPP mysqld স্পর্শ করা হয়নি।
- আসল `%APPDATA%\ApplyMate` ডেটা, database, secret, token প্রদর্শন করা হয়নি (ব্যবহৃত মানটি একটি path মাত্র)।
- এই রিপোর্ট ও backup ফাইল untracked, কোনো commit-এর অংশ নয়।

---
*রিপোর্ট ও backup ফাইলের SHA-256 completion message-এ দেওয়া হয়েছে।*
