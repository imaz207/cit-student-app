# الحزم والتوزيع والنشر

يصف هذا المستند كيف يُبنى إصدار Windows من التطبيق (مثبّت NSIS + نسخة محمولة)، وكيف يُنشر على
GitHub. الإصدار الحالي **1.1.0**.

## المخرجات

بعد تشغيل سكربت الحزم تصبح الملفات الجاهزة للتوزيع في `release\v<version>\` (مجلد محلي غير متعقَّب في git):

| الملف (للإصدار 1.1.0) | الوصف |
| --- | --- |
| `CIT-Student_1.1.0_x64-setup.exe` | مثبّت NSIS (للمستخدم الحالي، بلا حاجة لصلاحيات مدير) |
| `CIT-Student_1.1.0_x64-portable.exe` | النسخة المحمولة (نفس الملف التنفيذي مع الواجهة المضمّنة، بلا تثبيت) |
| `SHA256SUMS.txt` | بصمات SHA-256 للملفين |

نسخة Tauri الخام تبقى أيضاً في `target\release\` و`target\release\bundle\nsis\`.

## بناء الحزمة

```powershell
# الطريقة الموصى بها: svelte-check ثم cargo test ثم clippy (بـ -D warnings)
# ثم بناء الإصدار (LTO) ومثبّت NSIS وجمع المخرجات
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
2. يشغّل `npm --prefix ui run check` ثم `cargo test --workspace` ثم `cargo clippy --workspace --all-targets -- -D warnings`
   (تُتخطّى مع `-SkipChecks`).
3. يبني الإصدار عبر `npm --prefix ui run tauri -- build`:
   - `profile.release`: `opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`, `strip`.
   - الواجهة تُبنى أولاً (`beforeBuildCommand`) وتُضمَّن في الملف التنفيذي؛ لا يوجد mock تطوير في بناء الإنتاج.
4. ينسخ المثبّت والنسخة المحمولة إلى `release\v<version>\` بأسماء بدون مسافات (مناسبة لروابط
   التنزيل وGitHub Releases)، يحسب SHA-256 لكل منهما، يفحص حالة التوقيع، ويتأكد أن نسخة الملف
   التنفيذي تطابق إصدار `tauri.conf.json`.

## المثبّت (NSIS)

الإعدادات في `src-tauri/tauri.conf.json` تحت `bundle`:

- **`productName`**: `CIT Student`، **`identifier`**: `ly.edu.cit.student`، **الإصدار**: `1.1.0`
  (يجب أن تتطابق ثلاثة أماكن عند رفع الإصدار: `Cargo.toml` في `[workspace.package]`،
  `src-tauri/tauri.conf.json`، `ui/package.json`).
- **`installMode: currentUser`**: التثبيت للمستخدم الحالي فقط (بدون UAC ولا صلاحيات مدير) في
  `%LOCALAPPDATA%\CIT Student`.
- **اللغات**: `["Arabic", "English"]` — يختار المثبّت لغة النظام تلقائياً (العربية أولاً، والإنجليزية
  إن كانت لغة النظام إنجليزية)، بلا نافذة اختيار لغة. رسائل Tauri المخصّصة مترجمة في
  `src-tauri/nsis/Arabic.nsh` (نسخة مصقولة من ترجمة Tauri الرسمية).
- **الهوية البصرية**: أيقونة المثبّت/المُزيل `icons/icon.ico`، صورة الترويسة
  `nsis/installer-header.bmp` (150×57) والشريط الجانبي `nsis/installer-sidebar.bmp` (164×314)
  بنفس برتقالي/رمادي التطبيق وشعار التخرج.
- **WebView2**: `embedBootstrapper` (يُضمَّن برنامج التثبيت الصغير داخل المثبّت؛ إن كان WebView2
  غير موجود على الجهاز ينزّله المثبّت تلقائياً بصمت — وهو مثبَّت أصلاً على Windows 11 ومعظم
  أجهزة Windows 10).
- **`allowDowngrades: false`**: لا يُسمح بتثبيت إصدار أقدم فوق إصدار أحدث (في الوضع الصامت).
- **الضغط**: LZMA (أصغر حجم للمثبّت).
- **الاختصارات**: اختصار في قائمة ابدأ (واختصار سطح المكتب اختياري في صفحة الإنهاء) واسم
  البرنامج في «التطبيقات والميزات» مع مُزيل `uninstall.exe`.
- **البيانات**: المثبّت لا يضمّن أي بيانات مستخدم أو مفاتيح؛ قاعدة البيانات المحلية
  (`%LOCALAPPDATA%\cit-student-app\cit.db`) والأسرار (Windows Credential Manager) تبقى كما هي
  عند الترقية، ولا يحذفها إلغاء التثبيت (إلا بخيار «حذف بيانات التطبيق» في المُزيل).

## التوقيع الرقمي

**الإصدارات غير موقّعة رقمياً بقرار المشروع** — لا حاجة لشهادة توقيع ولا لإجراءات إضافية.
عند أول تشغيل قد يُظهر Windows SmartScreen تحذير «ناشر غير معروف»؛ هذا طبيعي لأي مثبّت غير موقّع
ولا يؤثر على عمل التطبيق (اضغط «مزيد من المعلومات» ثم «التشغيل على أي حال»).

> ملاحظة للمستقبل فقط: يحتفظ `scripts\package.ps1` بخيار اختياري `-CertThumbprint` لمن أراد
> توقيع إصدار لاحقاً بشهادة Authenticode (انظر `Get-Help .\scripts\package.ps1 -Full`)، وهو غير
> مستخدم في هذا المشروع.

## النشر على GitHub

- **المستودع العام**: <https://github.com/imaz207/cit-student-app> (ترخيص MIT).
- **الإصدارات المنشورة**:
  - `v1.0.0` — أول إصدار (المثبّت + النسخة المحمولة + `SHA256SUMS.txt`).
  - `v1.1.0` — إشعار التحديثات، بحث وتصفية، اختصارات لوحة مفاتيح، CI، صور وتوثيق.
  - أحدث إصدار: <https://github.com/imaz207/cit-student-app/releases/latest>
- **التحديث التلقائي**: التطبيق لا يثبّت تحديثات بنفسه؛ عند التشغيل يطلب (طلب عام مجهول) آخر
  إصدار من `https://api.github.com/repos/imaz207/cit-student-app/releases/latest`، وإن وُجد أحدث
  يظهر زر «إصدار جديد» يفتح صفحة التنزيل في المتصفح. يمكن إيقاف التحقق من الإعدادات ← المظهر.
- **تاريخ git**: لا يحتوي أرقام قيد حقيقية ولا بيانات شخصية، وبريد الكوميتات
  `226346549+imaz207@users.noreply.github.com`، والوسوم `v1.0.0` و`v1.1.0`.
- **أدوات النشر**: GitHub CLI (`gh`) مثبتة محمولة في `%LOCALAPPDATA%\Programs\gh\bin\gh.exe`،
  والحساب مربوط عبر `gh auth login` (بيانات الدخول في Windows Credential Manager)، و
  `gh auth setup-git` يجعل `git push` يستخدم نفس بيانات الدخول.

خطوات نشر إصدار جديد (مثلاً 1.1.1):

```powershell
# 1) رفع الإصدار في الأماكن الثلاثة + تحديث CHANGELOG.md (وأيضاً package.json إن لزم)
# 2) بناء الحزمة وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# 3) تأكيد الإصدار ثم الوسم والدفع
git add -A
git commit -m "Release 1.1.1"
git tag v1.1.1
git push origin master --tags

# 4) نشر الإصدار على GitHub مع الملفات الثلاثة (من جذر المستودع)
gh release create v1.1.1 `
  "release\v1.1.1\CIT-Student_1.1.1_x64-setup.exe" `
  "release\v1.1.1\CIT-Student_1.1.1_x64-portable.exe" `
  "release\v1.1.1\SHA256SUMS.txt" `
  --title "CIT Student 1.1.1" `
  --notes-file CHANGELOG.md --latest
```

- `gh` ليس في `PATH` افتراضياً في هذه البيئة؛ استخدم المسار الكامل
  `& "$env:LOCALAPPDATA\Programs\gh\bin\gh.exe"` أو أضف مجلده إلى `PATH`.
- يمكن أيضاً رفع الملفات الثلاثة يدوياً إلى أي مساحة توزيع إضافية (Google Drive، موقع الكلية…)،
  مع نشر `SHA256SUMS.txt` بجانبها ليتحقق الطالب من سلامة التنزيل:
  `Get-FileHash ".\CIT-Student_1.1.0_x64-setup.exe" -Algorithm SHA256`.

## اختبار دخان للمثبّت

بدون أي نوافذ مرئية (مناسب للتحقق الآلي):

```powershell
# تثبيت صامت
Start-Process -FilePath "release\v1.1.0\CIT-Student_1.1.0_x64-setup.exe" -ArgumentList "/S" -Wait
Get-ChildItem "$env:LOCALAPPDATA\CIT Student" -ErrorAction SilentlyContinue

# إلغاء التثبيت بصمت (مع بقاء بيانات المستخدم)
Start-Process -FilePath "$env:LOCALAPPDATA\CIT Student\uninstall.exe" -ArgumentList "/S" -Wait
```

نتائج الاختبار الفعلي للإصدار 1.1.0 (Windows، بدون فتح أي نافذة مرئية):

- التثبيت الصامت `/S` انتهى بالرمز 0، وأُنشئ المجلد `%LOCALAPPDATA%\CIT Student` ويحتوي
  `cit-student-app.exe` و`uninstall.exe`.
- سجل «التطبيقات والميزات» تحت `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall`:
  `DisplayName = CIT Student`، `DisplayVersion = 1.1.0`، `Publisher = CIT Student App`.
- أُنشئ اختصار قائمة ابدأ واختصار سطح المكتب.
- الملف التنفيذي: إصدار الملف 1.1.0، وPE subsystem = 2 (Windows GUI — بلا نافذة CMD).
- إلغاء التثبيت الصامت `/S` انتهى بالرمز 0 وأزال المجلد والسجل والاختصارات، بينما بقيت قاعدة
  البيانات المحلية `%LOCALAPPDATA%\cit-student-app\cit.db` سليمة.
- بصمات `SHA256SUMS.txt` طابقت الملفين، وحالة التوقيع `NotSigned` (الإصدارات غير موقّعة بقرار المشروع).

## استكشاف الأخطاء

- **`tauri` لا يجد `cargo`**: غالباً يوجد اقتباس شاذ في `PATH`؛ السكربت يزيله تلقائياً، ويدوياً:
  `$env:PATH = $env:PATH -replace '"',''`.
- **`tauri build` يفشل في تنزيل NSIS**: يحتاج أول بناء فقط إلى إنترنت لتنزيل NSIS وملحقاته
  (تُخزَّن في `%LOCALAPPDATA%\tauri\NSIS`).
- **`git push` يطلب تسجيل دخول ولا يكمل**: تأكد من وجود `gh` في `PATH` ثم نفّذ `gh auth setup-git`
  (يستخدمه `scripts\package.ps1` عند الحاجة عبر إضافة مجلد `gh` إلى `PATH`).
