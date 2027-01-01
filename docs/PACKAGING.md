# التغليف والتوزيع

يصف هذا المستند كيف يُبنى إصدار Windows (مثبّت NSIS ونسخة محمولة) وإصدار أندرويد (APK عالمي
موقّع محلياً)، وكيف يُنشر على GitHub.

## المخرجات

ينتج سكربت الحزم ملفات التوزيع في `release\v<version>\` (مجلد محلي غير متعقَّب في git):

| الملف | الوصف |
| --- | --- |
| `CIT-Student_<version>_x64-setup.exe` | مثبّت NSIS للمستخدم الحالي، بلا حاجة لصلاحيات مدير |
| `CIT-Student_<version>_x64-portable.exe` | نسخة محمولة: نفس الملف التنفيذي مع الواجهة المضمّنة، بلا تثبيت |
| `CIT-Student_<version>_universal.apk` | تطبيق أندرويد (Android 8.0+ / API 24+ مع Android System WebView 111+) لمعماريات arm64-v8a وarmeabi-v7a وx86_64، موقّع محلياً |
| `SHA256SUMS.txt` | بصمات SHA-256 لكل ملفات الإصدار |

تبقى نسخة Tauri الخام أيضاً في `target\release\` و`target\release\bundle\nsis\`، وAPK الخام في
`src-tauri\gen\android\app\build\outputs\apk\universal\release\`.

## بناء الحزمة

```powershell
# فحوصات ثم بناء الإصدار (LTO) ومثبّت NSIS وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# تخطّي الفحوصات عندما تكون قد شغّلتها للتو
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks

# إصدار مشترك: Windows + APK أندرويد عالمي موقّع + SHA256SUMS.txt
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Android

# بناء أندرويد فقط (بدون حزمة Windows)
powershell -ExecutionPolicy Bypass -File scripts\android-build.ps1
powershell -ExecutionPolicy Bypass -File scripts\android-build.ps1 -DebugBuild   # x86_64 للمحاكي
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
   - `profile.release`: `opt-level = "s"`، LTO، `codegen-units = 1`، `panic = "unwind"` (ضروري لالتقاط `catch_unwind` عند حدود JNI بدلاً من إجهاض العملية)، `strip`.
   - الواجهة تُبنى أولاً عبر `beforeBuildCommand` وتُضمَّن في الملف التنفيذي، ولا يوجد mock
     تطوير في بناء الإنتاج.
4. إن مُرِّر `-Android` يستدعي `scripts\android-build.ps1 -SkipChecks -NoCopy` لبناء APK عالمي
   موقّع، ثم ينسخ المثبّت والنسخة المحمولة وAPK إلى `release\v<version>\` بأسماء بدون مسافات
   (مناسبة لروابط التنزيل وGitHub Releases)، ويحسب SHA-256 لكل ملف في `SHA256SUMS.txt`، ويتأكد
   أن نسخة الملف التنفيذي تطابق إصدار `tauri.conf.json`.

## بناء أندرويد

### المتطلبات (مرة واحدة)

- **JDK 17** (`JAVA_HOME`) وNode.js 20.19+ (أو 22.12+) وRust stable مع أهداف أندرويد:
  `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`.
- **Android SDK** (`ANDROID_HOME`): platform `android-37.0` وbuild-tools حديث (36/37) وقبول
  التراخيص (`sdkmanager --licenses`)، و**NDK 29** (`NDK_HOME`، مثل
  `C:\Android\sdk\ndk\29.0.13846066`). يُنشئ Tauri مشروع Gradle تلقائياً في
  `src-tauri\gen\android` (غير متعقَّب في git) عند أول أمر `tauri android init`.
- **مفتاح توقيع الإصدار**: يُنشأ مرة واحدة عبر
  `powershell -ExecutionPolicy Bypass -File scripts\android-keystore.ps1` فيُنشئ
  `%USERPROFILE%\.android\cit-student-release.jks` وكلمة مرور عشوائية 40 حرفاً في
  `%USERPROFILE%\.android\cit-student-keystore-password.txt` (Alias: `cit-student`، PKCS12،
  RSA 4096). **انسخ الملفين إلى تخزين آمن واحتفظ بهما**: فقدان المفتاح يمنع إصدار تحديثات
  تُثبَّت فوق الإصدار الحالي بنفس المعرّف `ly.edu.cit.student`. لا ترفع المفتاح أو كلمة المرور
  إلى git أو CI أو أي خدمة.

### ما يفعله `scripts\android-build.ps1`

1. يجهّز متغيرات البيئة (`JAVA_HOME`/`ANDROID_HOME`/`NDK_HOME`/`PATH`)، ويوجّه
   `CARGO_TARGET_DIR` إلى مسار ASCII (مثل `%LOCALAPPDATA%\cit-android-target`) إذا كان مسار
   المستودع يحتوي محارف غير ASCII (لأن رابط NDK على Windows يفشل مع المسارات العربية).
2. يُنشئ `src-tauri\gen\android` عبر `tauri android init --ci` إن لم يكن موجوداً.
3. يطبّق ترقيعات Gradle محلية متكرّرة (idempotent) على المشروع المولَّد:
   - `android.overridePathCheck=true` في `gradle.properties` للسماح بمسار المشروع غير ASCII.
   - ضبط مسار `node` في `BuildTask.kt` إلى `node.exe` المطلق (بدل `node` بلا امتداد) حتى
     يستطيع Gradle مناداة واجهة Tauri CLI الخلفية لبناء مكتبة Rust لكل معمارية ونسخها إلى
     `jniLibs` قبل التغليف؛ وتُنظَّف `jniLibs` قبل كل بناء حتى لا تستخدم حزمة universal مكتبة
     قديمة من بناء debug أو معمارية غير مقصودة.
   - إضافة `<files-path name="cit_exports" path="cit-exports/" />` إلى `res/xml/file_paths.xml`
     حتى يتمكّن FileProvider الخاص بالتطبيق من مشاركة ملفات PDF/ICS ومعاينتها.
   - إضافة `signingConfigs.release` في `app/build.gradle.kts` تقرأ
     `CIT_ANDROID_KEYSTORE` و`CIT_ANDROID_KS_PASS` و`CIT_ANDROID_KEY_ALIAS` من بيئة العملية فقط
     (لا يُكتب أي سر في المستودع ولا في ملفات المشروع).
   - تعطيل R8 shrinking/obfuscation في نسخة الإصدار (`optimization { enable = false }`) لأن
     أصناف JNI وTauri/WorkManager/Room ومساعدات Android Keystore والطباعة تعتمد على أسمائها
     وتفادي كسر الاستدعاء بالانعكاس؛ التوفير في الحجم لا يستحق المخاطرة.
   - توليد أيقونات المشغّل (legacy مربعة ومستديرة + أيقونة تكيّفية للأندرويد 8+) وشاشة البداية
     من `src-tauri/icons/logo-1024.png`، وكتابة ألوان الشاشة (فاتح/داكن) وقوالب الثيمات.
   - فرض `android:usesCleartextTraffic="${usesCleartextTraffic}"` في البيان، وضبط
     `manifestPlaceholders` في Gradle بحيث تكون `false` لـ release و`true` لـ debug فقط، مع
     فشل واضح إذا تغيّر قالب Tauri.
4. يشغّل `tauri android build --apk --ci --target aarch64 armv7 x86_64` (أو `--debug --target
   x86_64` مع `-DebugBuild`)، فيبني Rust بـ LTO للمعماريات الثلاث ويلفّها في APK عالمي واحد
   باسم `app-universal-release.apk`.
5. يتحقق عبر `aapt` من `minSdk = 24` ووجود المعماريات الثلاث فقط (بلا x86)، وعبر `apksigner`
   من صحة التوقيع، ويتحقق من البيانات المدمجة/المحزومة وAPK من تعطيل النسخ الاحتياطي وقيمة
   `usesCleartextTraffic` المتوقعة (false للإصدار، true لتصحيح التطوير)، ثم يطبع SHA-256، وينسخ
   APK إلى `release\v<version>\` (إلا مع `-NoCopy`).
6. الخيار `-VerifyReleaseManifestOnly` يدمج بيان universalRelease عبر Gradle ويتحقق من
   `usesCleartextTraffic=false` وتعطيل النسخ الاحتياطي دون الحاجة إلى مفتاح توقيع؛ ويستدعيه CI
   للتحقق من سياسة الإصدار رغم أن CI يبني debug فقط.

### التوقيع والتوزيع

- **أسرار التوقيع**: `scripts/android-build.ps1` يقبل `CIT_ANDROID_KEYSTORE` و`CIT_ANDROID_KS_PASS`
  و`CIT_ANDROID_KEY_ALIAS` من البيئة (مناسب لأسرار CI) وإلا يقرأ الملفين المحليين تحت
  `%USERPROFILE%\.android`. يرفض السكربت أي مسار مفتاح أو كلمة مرور داخل المستودع، و`scripts/android-keystore.ps1`
  يقيّد صلاحيات الملفين للمستخدم الحالي قبل كتابة كلمة المرور. يفحص CI أيضاً عبر
  `scripts/check-secrets.ps1` عدم وجود مفاتيح أو أسرار توقيع في الملفات المتتبَّعة.
  أثناء التحقق من APK الإصدار يقارن السكربت بصمة SHA-256 لشهادة التوقيع مع الشهادة المتوقعة
  من keystore ويتطلب نجاح مخطط v2 عبر `apksigner verify`.
- التوقيع محلي فقط بمفتاح المشروع؛ سير عمل CI للفحوصات (svelte-check، اختبارات Vitest،
  cargo fmt/clippy/test، بناء debug وKotlin lint، والتحقق من بيان release) ولا يحمل أي مفتاح
  ولا يبني حزمة موقّعة.
- التوزيع عبر GitHub Releases فقط (لا Google Play)؛ يُثبَّت APK يدوياً مع السماح بالتثبيت من
  مصدر غير معروف، ويحدّث فوق الإصدار السابق دون فقدان البيانات.
- اسم التطبيق على المشغّل `CIT Student`، والمعرّف `ly.edu.cit.student`، و`minSdkVersion` في
  `tauri.conf.json` = 24.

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
# 2) بناء الحزمة المشتركة (Windows + Android) وجمع المخرجات
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Android

# 3) تأكيد التغييرات ثم الوسم والدفع
git add -A
git commit -m "Release X.Y.Z"
git tag vX.Y.Z
git push origin master --tags

# 4) نشر الإصدار على GitHub مع كل الملفات
gh release create vX.Y.Z `
  "release\vX.Y.Z\CIT-Student_X.Y.Z_x64-setup.exe" `
  "release\vX.Y.Z\CIT-Student_X.Y.Z_x64-portable.exe" `
  "release\vX.Y.Z\CIT-Student_X.Y.Z_universal.apk" `
  "release\vX.Y.Z\SHA256SUMS.txt" `
  --title "CIT Student X.Y.Z" `
  --notes-file CHANGELOG.md --latest
```

يمكن أيضاً رفع الملفات يدوياً إلى أي مساحة توزيع إضافية مع `SHA256SUMS.txt` بجانبها. لا ترفع
أبداً ملف `cit-student-release.jks` أو كلمة مروره إلى أي مكان عام.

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
- بصمات `SHA256SUMS.txt` تطابق كل ملفات الإصدار.
- مزايا 1.3.2 تُختبر يدوياً بعد التثبيت: فتح تفاصيل إعلان تظهر كنافذة كاملة في منتصف الشاشة،
  وتصدير PDF من كل الأقسام يعرض المستند الصحيح (وليس شاشة البداية) والجدول في صفحة أفقية واحدة،
  وإعدادات المساعد تبدأ بلا مزوّد أو موديل محدد، حاسبة
  «ماذا لو» بشريط تمرير 0–100، تحويل جداول الخطة/المقررات/كشف الدرجات إلى بطاقات على الجوال،
  إعداد حجم الواجهة (أربعة مستويات من 100% إلى 130%) وبقاء مستندات PDF بمقاس A4 الصحيح، وتوليد PDF
  لكل قسم والتحقق من أن جدول المحاضرات في صفحة أفقية واحدة كاملة.

### اختبار أندرويد (محاكي أو جهاز)

```powershell
# بناء نسخة تصحيح x86_64 وتثبيتها على محاكي/جهاز موصول (ADB)
powershell -ExecutionPolicy Bypass -File scripts\android-build.ps1 -DebugBuild
adb install -r src-tauri\gen\android\app\build\outputs\apk\universal\debug\app-universal-debug.apk
adb shell am start -n ly.edu.cit.student/.MainActivity
```

قائمة الدخان لأندرويد:

- تشغيل التطبيق بلا انهيار، اسم المشغّل `CIT Student`، أيقونة متكيّفة وشاشة بداية بهوية التطبيق،
  وعدم ظهور شاشة بوابة WebView على WebView 111+ (تظهر شاشة عربية واضحة عند عدم دعم
  `color-mix()` أو `100dvh`).
- تسجيل الدخول/الحساب المحفوظ يظهر بيانات حقيقية من قاعدة SQLite المحلية، وتعمل شاشات الجوال
  (شريط سفلي 4 + المزيد، بطاقات الجدول اليومية، ورقة البحث السفلي، صفحات الإعدادات، المساعد
  بملء الشاشة مع درج المحادثات)، وزر الرجوع المنطقي.
- تفعيل PIN ثم الخروج من التطبيق (Home) والعودة: تظهر شاشة القفل فوراً؛ ولا تظهر بيانات التطبيق
  في معاينة التطبيقات الحديثة أثناء الخلفية.
- تفعيل التذكيرات: يُطلب إذن الإشعارات (والمنبهات الدقيقة على Android 12/12L) عند التفعيل فقط؛
  تظهر المنبهات الدقيقة في `adb shell dumpsys alarm` (محاضرة قبل 10 دقائق، امتحان 18:00 مساء
  اليوم السابق و07:00 صباحاً)، ويعمل العامل الخلفي (WorkManager) بلا انهيار.
- «حفظ PDF»: تُفتح شاشة الطباعة داخل WebView ثم تظهر نافذة النجاح، ويُحفظ الملف في
  `/sdcard/Download/CIT Student/` (يظهر في `Downloads`)، ويفتح «معاينة الملف» شاشة المعاينة داخل
  التطبيق، ويعمل «مشاركة» وفتح `.ics`.
- إلغاء التثبيت وإعادة التثبيت، والتحقق من أن APK الإصدار موقّع (apksigner) ويحمل المعماريات
  الثلاث و`minSdk=24`.

## استكشاف الأخطاء

- **`tauri` لا يجد `cargo`**: غالباً يوجد اقتباس شاذ في `PATH`؛ السكربت يزيله تلقائياً، ويدوياً:
  `$env:PATH = $env:PATH -replace '"',''`.
- **فشل تنزيل NSIS أثناء `tauri build`**: يحتاج أول بناء فقط إلى إنترنت لتنزيل NSIS وملحقاته
  (تُخزَّن في `%LOCALAPPDATA%\tauri\NSIS`).
- **`git push` يطلب تسجيل دخول ولا يكمل**: مع GitHub CLI نفّذ `gh auth setup-git` مرة واحدة.
- **رسالة `Exit code: 1` بعد أوامر cargo الناجحة في PowerShell**: cargo يكتب تقدّمه على stderr؛
  الحكم يكون من مخرجات الاختبار (`test result: ok`).
- **فشل رابط NDK على Windows بسبب مسار عربي**: يجب أن يكون `CARGO_TARGET_DIR` مساراً إنجليزياً
  (السكربت يضبطه تلقائياً إلى `%LOCALAPPDATA%\cit-android-target`)؛ ولا تستخدم `subst` لأن أداة
  Tauri CLI تفشل معه في التحقق من مسار الأصول.
- **Gradle يرفض المسار**: تأكد من وجود `android.overridePathCheck=true` في
  `src-tauri\gen\android\gradle.properties` (السكربت يضيفه).
- **`SDK platform 37.0` في موضع غير متسق**: احذف مجلد platform اليدوي السابق إن وُجد
  (`platforms\android-37.0`) واترك النسخة التي نزّلها Gradle مع `package.xml` في مكانها.
- **فشل «Failed connecting to the Kotlin daemon»**: تحذير غير قاتل؛ Gradle يكمل الترجمة في
  العملية نفسها (fallback) وينجح البناء.
- **APK موقّع بمفتاح خطأ أو عدم وجود توقيع في الإصدار**: تحقق من وجود ملفي
  `%USERPROFILE%\.android\cit-student-*` قبل البناء، وأن السكربت يعرض `apksigner verify` بنجاح.
