# التغليف والتوزيع

يصف هذا المستند كيف يُبنى إصدار Windows من التطبيق (مثبّت NSIS ونسخة محمولة)، وكيف يُنشر على
GitHub.

## المخرجات

ينتج سكربت الحزم ملفات التوزيع في `release\v<version>\` (مجلد محلي غير متعقَّب في git):

| الملف | الوصف |
| --- | --- |
| `CIT-Student_<version>_x64-setup.exe` | مثبّت NSIS للمستخدم الحالي، بلا حاجة لصلاحيات مدير |
| `CIT-Student_<version>_x64-portable.exe` | نسخة محمولة: نفس الملف التنفيذي مع الواجهة المضمّنة، بلا تثبيت |
| `SHA256SUMS.txt` | بصمات SHA-256 للملفين |

تبقى نسخة Tauri الخام أيضاً في `target\release\` و`target\release\bundle\nsis\`.

## بناء الحزمة

```powershell
# فحوصات ثم بناء الإصدار (LTO) ومثبّت NSIS وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# تخطّي الفحوصات عندما تكون قد شغّلتها للتو
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks
```

أو بناء الحزمة مباشرة عبر Tauri CLI (بدون جمع المخرجات أو ملف البصمات):

```powershell
cd ui
npm run tauri -- build
```

ماذا يفعل `scripts\package.ps1`:

1. يقرأ الإصدار من `src-tauri/tauri.conf.json` ويطبّع `PATH` (إزالة أي اقتباس شاذ).
2. يشغّل `npm --prefix ui run check` ثم `cargo test --workspace` ثم
   `cargo clippy --workspace --all-targets -- -D warnings` (تُتخطّى مع `-SkipChecks`).
3. يبني الإصدار عبر `npm --prefix ui run tauri -- build`:
   - `profile.release`: `opt-level = "s"`، LTO، `codegen-units = 1`، `panic = "abort"`، `strip`.
   - الواجهة تُبنى أولاً عبر `beforeBuildCommand` وتُضمَّن في الملف التنفيذي، ولا يوجد mock
     تطوير في بناء الإنتاج.
4. ينسخ المثبّت والنسخة المحمولة إلى `release\v<version>\` بأسماء بدون مسافات (مناسبة لروابط
   التنزيل وGitHub Releases)، ويحسب SHA-256 لكل منهما في `SHA256SUMS.txt`، ويتأكد أن نسخة الملف
   التنفيذي تطابق إصدار `tauri.conf.json`.

## المثبّت (NSIS)

الإعدادات في `src-tauri/tauri.conf.json` تحت `bundle`:

- **`productName`**: `CIT Student`، **`identifier`**: `ly.edu.cit.student`. يجب أن يتطابق الإصدار
  في ثلاثة أماكن: `[workspace.package]` في `Cargo.toml`، و`src-tauri/tauri.conf.json`،
  و`ui/package.json`.
- **`installMode: currentUser`**: التثبيت للمستخدم الحالي فقط (بدون UAC ولا صلاحيات مدير) في
  `%LOCALAPPDATA%\CIT Student`.
- **اللغات**: `["Arabic", "English"]` — يختار المثبّت لغة النظام تلقائياً (العربية أولاً،
  والإنجليزية إن كانت لغة النظام إنجليزية) بلا نافذة اختيار لغة. رسائل Tauri المخصّصة مترجمة في
  `src-tauri/nsis/Arabic.nsh`.
- **الهوية البصرية**: أيقونة المثبّت والمُزيل `icons/icon.ico`، وصورة الترويسة
  `nsis/installer-header.bmp` (150×57)، والشريط الجانبي `nsis/installer-sidebar.bmp` (164×314).
- **WebView2**: `embedBootstrapper` — يُضمَّن برنامج التثبيت الصغير داخل المثبّت، وإن كان WebView2
  غير موجود على الجهاز ينزّله المثبّت تلقائياً بصمت.
- **`allowDowngrades: false`**: لا يُسمح بتثبيت إصدار أقدم فوق إصدار أحدث في الوضع الصامت.
- **الضغط**: LZMA.
- **الاختصارات**: اختصار في قائمة ابدأ (واختصار سطح المكتب اختياري في صفحة الإنهاء)، واسم
  البرنامج في «التطبيقات والميزات» مع مُزيل `uninstall.exe`.
- **البيانات**: المثبّت لا يضمّن أي بيانات مستخدم أو مفاتيح؛ قاعدة البيانات المحلية
  (`%LOCALAPPDATA%\cit-student-app\cit.db`) والأسرار (Windows Credential Manager) تبقى كما هي
  عند الترقية، ولا يحذفها إلغاء التثبيت (إلا بخيار «حذف بيانات التطبيق» في المُزيل).

## التوقيع الرقمي

الإصدارات غير موقّعة رقمياً بقرار المشروع؛ لا توجد شهادة توقيع ولا خطوات إضافية مطلوبة. عند أول
تشغيل قد يُظهر Windows SmartScreen تحذير «ناشر غير معروف» — اضغط «مزيد من المعلومات» ثم «التشغيل
على أي حال». التوزيع عبر GitHub Releases مع `SHA256SUMS.txt` يتيح التحقق من سلامة الملفات
بصرياً:

```powershell
Get-FileHash ".\CIT-Student_<version>_x64-setup.exe" -Algorithm SHA256
```

## النشر على GitHub

- المستودع: <https://github.com/imaz207/cit-student-app> (ترخيص MIT).
- الإصدارات المنشورة: <https://github.com/imaz207/cit-student-app/releases> (أحدث إصدار:
  <https://github.com/imaz207/cit-student-app/releases/latest>).
- **إشعار التحديثات في التطبيق**: لا يثبّت التطبيق التحديثات بنفسه؛ عند التشغيل يطلب (طلب عام
  مجهول) آخر إصدار من
  `https://api.github.com/repos/imaz207/cit-student-app/releases/latest`، وإن وُجد إصدار أحدث
  يظهر زر «إصدار جديد» يفتح صفحة التنزيل في المتصفح. يمكن إيقاف التحقق من الإعدادات ← المظهر.

خطوات نشر إصدار جديد:

```powershell
# 1) تحديث الإصدار في الأماكن الثلاثة + CHANGELOG.md (ثم package-lock.json)
# 2) بناء الحزمة وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# 3) تأكيد التغييرات ثم الوسم والدفع
git add -A
git commit -m "Release X.Y.Z"
git tag vX.Y.Z
git push origin master --tags

# 4) نشر الإصدار على GitHub مع الملفات الثلاثة
gh release create vX.Y.Z `
  "release\vX.Y.Z\CIT-Student_X.Y.Z_x64-setup.exe" `
  "release\vX.Y.Z\CIT-Student_X.Y.Z_x64-portable.exe" `
  "release\vX.Y.Z\SHA256SUMS.txt" `
  --title "CIT Student X.Y.Z" `
  --notes-file CHANGELOG.md --latest
```

يمكن أيضاً رفع الملفات الثلاثة يدوياً إلى أي مساحة توزيع إضافية مع `SHA256SUMS.txt` بجانبها.

## التحقق من الحزمة

بدون أي نوافذ مرئية:

```powershell
# تثبيت صامت
Start-Process -FilePath "release\v<version>\CIT-Student_<version>_x64-setup.exe" -ArgumentList "/S" -Wait
Get-ChildItem "$env:LOCALAPPDATA\CIT Student" -ErrorAction SilentlyContinue

# إلغاء التثبيت بصمت (مع بقاء بيانات المستخدم)
Start-Process -FilePath "$env:LOCALAPPDATA\CIT Student\uninstall.exe" -ArgumentList "/S" -Wait
```

ما يجب أن يتحقق منه اختبار الدخان:

- التثبيت الصامت ينتهي بالرمز 0، ويُنشئ `%LOCALAPPDATA%\CIT Student` ويحتوي
  `cit-student-app.exe` و`uninstall.exe`.
- سجل «التطبيقات والميزات» تحت `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall` يحتوي
  `DisplayName = CIT Student`، و`DisplayVersion` مطابق للإصدار، و`Publisher = CIT Student App`.
- اختصار قائمة ابدأ واختصار سطح المكتب.
- إصدار الملف التنفيذي مطابق، وPE subsystem = 2 (Windows GUI — بلا نافذة CMD).
- إلغاء التثبيت الصامت يزيل المجلد والسجل والاختصارات، وتبقى قاعدة البيانات المحلية
  `%LOCALAPPDATA%\cit-student-app\cit.db` سليمة (وكذلك أسرار مستخدم Windows في Credential Manager،
  ومنها `pin-hash` إن وُجد).
- بصمات `SHA256SUMS.txt` تطابق الملفين.
- مزايا 1.2.0 الاختيارية تُختبر يدوياً بعد التثبيت: الإعلانات (تظهر بعد الدخول فقط وفيها تفاصيل
  كاملة)، تصدير `.ics` (ملف صالح في `Documents\CIT Student`)، البحث السريع `Ctrl+K`، التذكيرات
  (إشعار تجريبي + أيقونة علبة النظام + إخفاء النافذة عند الإغلاق مع تفعيلها)، والتشغيل التلقائي
  (يُضاف إلى بدء تشغيل Windows ويُزال عند تعطيله)، وقفل PIN (إعادة تشغيل التطبيق تُظهر شاشة القفل).

## استكشاف الأخطاء

- **`tauri` لا يجد `cargo`**: غالباً يوجد اقتباس شاذ في `PATH`؛ السكربت يزيله تلقائياً، ويدوياً:
  `$env:PATH = $env:PATH -replace '"',''`.
- **فشل تنزيل NSIS أثناء `tauri build`**: يحتاج أول بناء فقط إلى إنترنت لتنزيل NSIS وملحقاته
  (تُخزَّن في `%LOCALAPPDATA%\tauri\NSIS`).
- **`git push` يطلب تسجيل دخول ولا يكمل**: مع GitHub CLI نفّذ `gh auth setup-git` مرة واحدة.
- **رسالة `Exit code: 1` بعد أوامر cargo الناجحة في PowerShell**: cargo يكتب تقدّمه على stderr؛
  الحكم يكون من مخرجات الاختبار (`test result: ok`).
