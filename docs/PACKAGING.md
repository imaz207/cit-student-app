# الحزم والتوقيع والنشر (المرحلة 5)

يصف هذا المستند كيف يُبنى إصدار Windows من التطبيق (مثبّت NSIS + نسخة محمولة)، وكيف يُوقَّع
رقمياً، وكيف يُنشر. الإصدار الحالي **1.0.0**.

## المخرجات

بعد تشغيل سكربت الحزم تصبح الملفات الجاهزة للتوزيع في `release\v1.0.0\` (مجلد محلي غير متعقَّب في git):

| الملف | الوصف |
| --- | --- |
| `CIT-Student_1.0.0_x64-setup.exe` | مثبّت NSIS (للمستخدم الحالي، بلا حاجة لصلاحيات مدير) |
| `CIT-Student_1.0.0_x64-portable.exe` | النسخة المحمولة (نفس الملف التنفيذي مع الواجهة المضمّنة، بلا تثبيت) |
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

1. يتحقق من `ui/package.json` و`src-tauri/tauri.conf.json` (الإصدار) ويطبّع `PATH` (إزالة أي اقتباس شاذ).
2. يشغّل `npm --prefix ui run check` ثم `cargo test --workspace` ثم `cargo clippy --workspace --all-targets -- -D warnings`
   (تُتخطّى مع `-SkipChecks`).
3. يبني الإصدار عبر `npm --prefix ui run tauri -- build`:
   - `profile.release`: `opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`, `strip`.
   - الواجهة تُبنى أولاً (`beforeBuildCommand`) وتُضمَّن في الملف التنفيذي؛ لا يوجد mock تطوير في بناء الإنتاج.
4. ينسخ المثبّت والنسخة المحمولة إلى `release\v<version>\`، يحسب SHA-256 لكل منهما، يفحص التوقيع
   (`Get-AuthenticodeSignature`)، ويتأكد أن نسخة الملف التنفيذي تطابق إصدار `tauri.conf.json`.
5. عند طلب التوقيع يمرّر إعداد الشهادة كملف `--config` مؤقت (يُحذف بعد البناء) فلا تُكتب أي بيانات
   شهادة داخل المستودع.

## المثبّت (NSIS)

الإعدادات في `src-tauri/tauri.conf.json` تحت `bundle`:

- **`productName`**: `CIT Student`، **`identifier`**: `ly.edu.cit.student`، **الإصدار**: `1.0.0`
  (يجب أن تتطابق ثلاثة أماكن عند رفع الإصدار: `Cargo.toml` في `[workspace.package]`،
  `src-tauri/tauri.conf.json`، `ui/package.json`).
- **`installMode: currentUser`**: التثبيت للمستخدم الحالي فقط (بدون UAC ولا صلاحيات مدير) — مناسب
  لطالب على جهاز الكلية أو جهازه الشخصي. مسار التثبيت الافتراضي تحت `%LOCALAPPDATA%`.
- **اللغات**: `["Arabic", "English"]` — يختار المثبّت لغة النظام تلقائياً (العربية أولاً، والإنجليزية
  إن كانت لغة النظام إنجليزية)، بلا نافذة اختيار لغة. رسائل Tauri المخصّصة مترجمة في
  `src-tauri/nsis/Arabic.nsh` (نسخة مصقولة من ترجمة Tauri الرسمية).
- **الهوية البصرية**: أيقونة المثبّت/المُزيل `icons/icon.ico`، صورة الترويسة
  `nsis/installer-header.bmp` (150×57) والشريط الجانبي `nsis/installer-sidebar.bmp` (164×314)
  بنفس برتقالي/رمادي التطبيق وشعار التخرج.
- **WebView2**: `embedBootstrapper` (يُضمَّن برنامج التثبيت الصغير داخل المثبّت؛ إن كان WebView2
  غير موجود على الجهاز ينزّله المثبّت تلقائياً بصمت — وهو مثبَّت أصلاً على Windows 11 ومعظم
  أجهزة Windows 10).
- **`allowDowngrades: false`**: لا يُسمح بتثبيت إصدار أقدم فوق إصدار أحدث (في الوضع الصامت)،
  ويُطلب من المستخدم إلغاء التثبيت أولاً في الوضع الرسومي.
- **الضغط**: LZMA (أصغر حجم للمثبّت).
- **الاختصارات**: اختصار في قائمة ابدأ (واختصار سطح المكتب اختياري في صفحة الإنهاء) واسم
  البرنامج في «التطبيقات والميزات» مع مُزيل `uninstall.exe`.
- **البيانات**: المثبّت لا يضمّن أي بيانات مستخدم أو مفاتيح؛ قاعدة البيانات المحلية
  (`%LOCALAPPDATA%\cit-student-app\cit.db`) والأسرار (Windows Credential Manager) تبقى كما هي
  عند الترقية، ولا يحذفها إلغاء التثبيت (إلا بخيار «حذف بيانات التطبيق» في المُزيل).

## التوقيع الرقمي (Authenticode)

> **الحالة الحالية**: المثبّت والنسخة المحمولة **غير موقّعة** لأن التوقيع يتطلب شهادة توقيع كود
> صادرة من جهة معتمدة (OV/EV Code Signing) وليست متوفرة في المشروع. عند أول تشغيل قد يُظهر
> Windows SmartScreen تحذير «ناشر غير معروف»؛ هذا طبيعي لأي مثبّت غير موقّع ولا يمكن تجاوزه
> برمجياً دون شهادة موثوقة.

### خيارات الشهادة

| الخيار | التكلفة | ملاحظات |
| --- | --- | --- |
| **Certum Open Source Code Signing in the Cloud** | 49 يورو/سنة | للمطوّر الفرد، اسم الشهادة «Open Source Developer …»، بدون بطاقة/قارئ (SimplySign على الهاتف + سطح المكتب)، وتشترط مستودعاً عاماً يوضّح ملكيتك للمشروع + إثبات هوية + فاتورة مرافق. متجر: <https://shop.certum.eu/open-source-code-signing-on-simplysign.html> |
| **SignPath Foundation** | مجانية | للمشاريع المفتوحة؛ الشهادة باسم SignPath Foundation (الناشر يظهر «SignPath Foundation»)، وتحتاج GitHub Actions وموافقة على المشروع وسياسة توقيع على الصفحة الرئيسية ([الشروط](https://signpath.org/terms)) |
| مركز إصدار آخر (Sectigo/DigiCert/SSL.com…) | ~200–400 يورو/سنة | شهادات OV/EV للشركات أو الأفراد؛ غالباً تتطلب رمزاً/سحابة توقيع خاصة بكل مزوّد |

مع Certum Cloud: بعد الشراء والتحقق وتثبيت **SimplySign Desktop** وتسجيل الدخول، تظهر شهادة
التوقيع في مخزن شهادات Windows للمستخدم الحالي؛ نأخذ بصمة SHA-1 من `Cert:\CurrentUser\My` ونمرّرها
لسكربت الحزم. (نتأكد من عمل السكربت معها مباشرة عند توفر الشهادة.)

المتطلبات:

1. شهادة **Code Signing** (ملف PFX أو بطاقة/HSM أو سحابة توقيع) صادرة لاسم الناشر الذي تريده
   (مثلاً اسمك أو «CIT Student App»). شهادات EV تعطي سمعة أفضل لدى SmartScreen لكنها ليست شرطاً.
2. استيراد الشهادة مع مفتاحها الخاص إلى مخزن المستخدم الحالي `Cert:\CurrentUser\My`.
3. `signtool.exe` من **Windows SDK Signing Tools** (يُضاف إلى `PATH` أو يكتشفه السكربت تلقائياً
   تحت `C:\Program Files (x86)\Windows Kits\10\bin`).

التوقيع:

```powershell
# SHA-1 thumbprint للشهادة (بدون مسافات)
$env:CIT_SIGN_THUMBPRINT = "A1B2C3D4E5F6..."
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks

# أو خادم توقيت مختلف (RFC 3161)
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks `
  -CertThumbprint "A1B2C3D4E5F6..." -TimestampUrl "http://timestamp.sectigo.com"
```

ما الذي يحدث عند التوقيع:

- السكربت يتحقق من وجود الشهادة ومفتاحها الخاص ومن توفر `signtool.exe`.
- يُنشئ ملف إعداد مؤقت يُمرَّر إلى `tauri build --config` يحتوي
  `certificateThumbprint` + `digestAlgorithm: "sha256"` + `timestampUrl` + `tsp: true`،
  فيوقّع Tauri الملف التنفيذي ثم المثبّت (باستخدام `signtool` وخادم التوقيت).
- بعد البناء يتحقق السكربت من `Get-AuthenticodeSignature` لكل ملف؛ إن لم تكن الحالة `Valid`
  يفشل البناء برسالة واضحة.

التحقق اليدوي لاحقاً:

```powershell
Get-AuthenticodeSignature "release\v1.0.0\CIT-Student_1.0.0_x64-setup.exe" | Format-List Status, SignerCertificate, TimeStamperCertificate
Get-FileHash "release\v1.0.0\CIT-Student_1.0.0_x64-setup.exe" -Algorithm SHA256
```

## النشر

قائمة تحقق قبل كل إصدار:

- [ ] تحديث الإصدار في الأماكن الثلاثة (`Cargo.toml`، `src-tauri/tauri.conf.json`، `ui/package.json`)
      وتحديث [CHANGELOG.md](../CHANGELOG.md).
- [ ] `scripts\package.ps1` ينجح بلا أخطاء (كل الاختبارات وclippy نظيفان).
- [ ] اختبار دخان للمثبّت (أدناه) على نسخة/جهاز نظيف إن أمكن.
- [ ] التوقيع إن توفرت الشهادة (`-CertThumbprint`).
- [ ] عدم رفع `release\` أو `target\` أو `screenshots\` أو أي قاعدة بيانات/مفاتيح إلى المستودع.

### المستودع والنشر الحالي

- المستودع العام: <https://github.com/imaz207/cit-student-app> (ترخيص MIT، 9 كوميتات).
- الإصدار المنشور: <https://github.com/imaz207/cit-student-app/releases/tag/v1.0.0> (أحدث إصدار:
  <https://github.com/imaz207/cit-student-app/releases/latest>) ويحتوي المثبّت والنسخة المحمولة
  و`SHA256SUMS.txt`.
- تاريخ git نُظّف قبل الرفع: لا يحتوي رقم قيد حقيقياً ولا بيانات شخصية، وبريد الكوميتات
  `226346549+imaz207@users.noreply.github.com`، والوسم `v1.0.0` يشير إلى كوميت الإصدار.
- أداة النشر: GitHub CLI (`gh`) مثبتة محمولة في `%LOCALAPPDATA%\Programs\gh\bin\gh.exe`، والحساب
  مربوط عبر `gh auth login` (بيانات الدخول في Windows Credential Manager)، و`gh auth setup-git`
  يجعل `git push` يستخدم نفس بيانات الدخول.

خطوات نشر إصدار جديد (مثلاً 1.0.1):

```powershell
# 1) رفع الإصدار في الأماكن الثلاثة + تحديث CHANGELOG.md
# 2) بناء الحزمة وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# 3) تأكيد الإصدار ثم الوسم والدفع
git add -A
git commit -m "Release 1.0.1"
git tag v1.0.1
git push origin master --tags

# 4) نشر الإصدار على GitHub مع الملفات الثلاثة
gh release create v1.0.1 `
  "release\v1.0.1\CIT-Student_1.0.1_x64-setup.exe" `
  "release\v1.0.1\CIT-Student_1.0.1_x64-portable.exe" `
  "release\v1.0.1\SHA256SUMS.txt" `
  --title "CIT Student 1.0.1" `
  --notes-file CHANGELOG.md --latest
```

يمكن أيضاً رفع الملفات الثلاثة يدوياً إلى أي مساحة توزيع إضافية (Google Drive، موقع الكلية…)، مع
نشر `SHA256SUMS.txt` بجانبها ليتحقق الطالب من سلامة التنزيل:

```powershell
Get-FileHash ".\CIT-Student_1.0.0_x64-setup.exe" -Algorithm SHA256
```

## اختبار دخان للمثبّت

بدون أي نوافذ مرئية (مناسب للتحقق الآلي):

```powershell
# تثبيت صامت
Start-Process -FilePath "release\v1.0.0\CIT-Student_1.0.0_x64-setup.exe" -ArgumentList "/S" -Wait
# التحقق من الملفات المثبتة (راجع المسار أدناه)
Get-ChildItem "$env:LOCALAPPDATA\CIT Student" -ErrorAction SilentlyContinue

# إلغاء التثبيت بصمت (مع بقاء بيانات المستخدم)
Start-Process -FilePath "$env:LOCALAPPDATA\CIT Student\uninstall.exe" -ArgumentList "/S" -Wait
```

نتائج الاختبار الفعلي للإصدار 1.0.0 (Windows، بدون فتح أي نافذة مرئية):

- التثبيت الصامت `/S` انتهى بالرمز 0، وأُنشئ المجلد `%LOCALAPPDATA%\CIT Student` ويحتوي
  `cit-student-app.exe` (‏6.11 MB) و`uninstall.exe`.
- سجل «التطبيقات والميزات» تحت `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall`:
  `DisplayName = CIT Student`، `DisplayVersion = 1.0.0`، `Publisher = CIT Student App`.
- أُنشئ اختصار قائمة ابدأ واختصار سطح المكتب.
- الملف التنفيذي: إصدار الملف 1.0.0، وPE subsystem = 2 (Windows GUI — بلا نافذة CMD).
- إلغاء التثبيت الصامت `/S` انتهى بالرمز 0 وأزال المجلد والسجل والاختصارات، بينما بقيت قاعدة
  البيانات المحلية `%LOCALAPPDATA%\cit-student-app\cit.db` سليمة.
- بصمات `SHA256SUMS.txt` طابقت الملفين، وحالة التوقيع `NotSigned` (لا توجد شهادة بعد).
- حجم المثبّت 4.22 MB والنسخة المحمولة 6.11 MB.

## استكشاف الأخطاء

- **`tauri` لا يجد `cargo`**: غالباً يوجد اقتباس شاذ في `PATH`؛ السكربت يزيله تلقائياً، ويدوياً:
  `$env:PATH = $env:PATH -replace '"',''`.
- **`signtool.exe was not found`**: ثبّت Windows SDK (مكوّن Signing Tools) أو أضف مجلد `x64` الذي
  يحتوي `signtool.exe` إلى `PATH`.
- **`Certificate ... was not found in Cert:\CurrentUser\My`**: استورد الشهادة للمستخدم الحالي:
  `Import-PfxCertificate -FilePath cert.pfx -CertStoreLocation Cert:\CurrentUser\My`.
- **`tauri build` يفشل في تنزيل NSIS**: يحتاج أول بناء فقط إلى إنترنت لتنزيل NSIS وملحقاته
  (تُخزَّن في `%LOCALAPPDATA%\tauri\NSIS`).
