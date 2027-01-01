# المعمارية

## نظرة عامة

```
┌────────────────────────────┐      ┌─────────────────────────────┐
│  الواجهة (Svelte 5 + TS)   │◄────►│  src-tauri (Tauri 2)        │
│  RTL، فاتح/داكن، محادثات   │ IPC  │  أوامر رقيقة + أحداث بث     │
└────────────────────────────┘      └──────────────┬──────────────┘
                                                   │
                         ┌─────────────────────────┴─────────────────────────┐
                         ▼                                                   ▼
              ┌──────────────────────┐                          ┌──────────────────────┐
              │       cit-core       │                          │        cit-ai        │
              │ HTTP + جلسة + تحليل  │                          │ مزوّد + أدوات + وكيل │
              │ SQLite + مزامنة      │                          │ سياق + محادثات       │
              │ مخزن أسرار Windows   │                          │ (يعتمد على cit-core) │
              └──────────┬───────────┘                          └──────────┬───────────┘
                         ▼                                                 ▼
        erp.cit.edu.ly (HTTPS) · cit.edu.ly (HTTPS، إعلانات عامة)     أي مزوّد OpenAI-compatible (HTTPS)
```

`cit-core` و`cit-ai` مستقلان تماماً عن Tauri ويمكن تشغيلهما من `cit-cli` والاختبارات. على أندرويد
يُضاف `crates/cit-mobile` كإضافة Tauri محلية (Kotlin + Rust) توفّر مخزن الأسرار وجدولة الخلفية
والإشعارات والطباعة والتكامل مع دورة حياة النشاط، بينما تبقى كل منطق الشبكة والبيانات في
`cit-core`/`cit-ai` و`src-tauri`.

## cit-core

| الملف | المسؤولية |
| --- | --- |
| `client.rs` | `CitClient`: جلسة HTTP للمنظومة، تسجيل الدخول/الخروج، جلب الصفحات، فحص `result.php`، جلب الصورة الشخصية. يفرض HTTPS ومضيف `erp.cit.edu.ly`، لا يتبع التحويلات تلقائياً، ويطبّق فاصلاً زمنياً بين الطلبات. |
| `site.rs` | `CitSiteClient`: عميل HTTP عام مجهول لموقع الكلية `https://cit.edu.ly` (بلا كوكيز ولا جلسة)، HTTPS فقط ومضيف مثبّت، بلا تحويلات، وحد 2MB للصفحة. |
| `announcements.rs` | `AnnouncementService`: مزامنة الإعلانات من الصفحة الرئيسية + صفحات التفاصيل الناقصة فقط، تخزينها محلياً (حتى 60 إعلاناً) وخدمة النسخة المحفوظة دون إنترنت. |
| `models/` | بنى البيانات (`Dashboard`, `Timetable`, `ExamSchedule`, `CoursesPage`, `Transcript`, `RequiredPlan`, `ContactPage`, `GenericPage`, `Announcement`) بصيغة camelCase وسمة `#[serde(default)]` لتحمّل تطوّر المخطط. |
| `parsers/` | محلّلات HTML لكل صفحة، ومحلّل الإعلانات (`announcements.rs`)، مختبرة على fixtures حقيقية مجهّلة. |
| `study.rs` | حسابات الدراسة في Rust: تقييم الغياب/الحرمان لكل مقرر (`evaluate_absence`، قاعدة صارمة `percent > threshold` وحد افتراضي 25% قابل للتعديل)، ملخص اليوم (`today_briefing`)، اتجاه المعدل وحاسبة «ماذا لو» (`gpa_overview`, `gpa_simulate`)، وإعدادات الدراسة (`study.settings`). |
| `ics.rs` | توليد ملفات التقويم `.ics` للجدول والامتحانات وكتابتها بأسماء فريدة. |
| `store.rs` | SQLite (WAL) عبر `rusqlite`: `meta`, `accounts`, `snapshots`, `section_status`, `photos`, `settings`, `chat_conversations`, `chat_messages`, `announcements`. |
| `sync.rs` | `SyncEngine`: جلب كل الأقسام الثمانية بالتوازي المنطقي مع حالات لكل قسم، إعادة تسجيل دخول واحدة عند انتهاء الجلسة، إيقاف مبكر عند انقطاع الشبكة. |
| `secrets.rs` | `SecretStore` + `WindowsSecretStore` (Windows Credential Manager، Windows فقط) + `MemorySecretStore` للاختبارات. على أندرويد تُنفَّذ الواجهة نفسها في `cit-mobile` عبر `AndroidSecretStore` (Android Keystore). `Credentials` تُصفَّر من الذاكرة عند الإسقاط (`zeroize`). |
| `service.rs` | `CitService`: واجهة عالية المستوى (`sign_in`, `sync_last`, `sync_now`, `cached_data`, `startup_state`, `sign_out`, `forget_account`, حفظ/قراءة مفتاح AI). |
| `error.rs` | `CoreError` برسائل عربية مناسبة للمستخدم ورمز ثابت `code()`. |

### مفاتيح الأسرار

أسماء الخدمة في Windows Credential Manager (`cit-student-app`) وفي تخزين Android المشفّر هي
المفاتيح نفسها:

- `erp-password:{account_id}` — كلمة مرور المنظومة (لإعادة تسجيل الدخول التلقائي).
- `erp-session:{account_id}` — كوكي جلسة `PHPSESSID`.
- `ai-api-key:{provider_id}` — مفتاح مزوّد الذكاء الاصطناعي.
- `pin-hash` — بصمة PHC (Argon2id) لرمز قفل التطبيق الاختياري، وليس الرمز نفسه.

`account_id = "acc_" + أول 16 حرفاً من sha256("cit:" + student_id)` — معرّف غامض وثابت متعدد الحسابات من اليوم الأول.

### دلالات المزامنة

- لكل قسم حالة: `fresh | blocked | unavailable | failed` تُخزَّن في `section_status`، والحمولة في `snapshots` مع hash لكشف التغيّر (`changed`).
- فشل قسم لا يمسح بياناته القديمة؛ تُحدَّث الحالة ويُبقي `CachedData` آخر لقطة ناجحة.
- `SessionExpired` → إعادة تسجيل دخول واحدة بكلمة المرور المحفوظة ثم إعادة المحاولة.
- خطأ شبكة → خطأ قاتل يوقف المزامنة مبكراً (المطلوب: العمل بآخر نسخة محفوظة).
- `InvalidCredentials` → خطأ قاتل، ولا يُحفظ شيء عند فشل تسجيل الدخول الأول.
- `result.php`: تحويل إلى `thisterm.php` = `Blocked` برسالة، و200 = `Available` (صفحة عامة).
- الصورة الشخصية اختيارية (مطفأة افتراضياً) وتُتحقق من مسار الصورة ضد اجتياز المسارات.

## cit-ai

| الملف | المسؤولية |
| --- | --- |
| `provider.rs` | `AiClient`: `POST {base}/chat/completions` مع بث SSE و`GET {base}/models`، تحقق صارم من Base URL (HTTPS فقط، ويُسمح بـ http للمضيف المحلي)، تجميع فروق النص كل ~40ms/80 حرفاً، فك ترميز UTF-8 عبر حدود الحزم، وقبول رد JSON عادي إن لم يدعم المزوّد البث. |
| `settings.rs` | `AiSettings` (تُخزَّن في جدول `settings` تحت `ai.settings`)، و`ToolMode`، و21 إعداد مزوّد جاهزاً (أولها `token-harbor` الافتراضي وآخرها `openai-compatible` للمزوّد المخصّص). |
| `tools.rs` | `ToolEngine` + `ToolBackend`: 15 أداة قراءة/تحديث/تنقل (منها `get_today_briefing`, `evaluate_absence`, `get_announcements`, `simulate_gpa` + أداة `get_contact_messages` اختيارية = 16)، وبناء الأشكال المضغوطة (`shape_*`) مع الحسابات في Rust. `ToolBackend` يوفّر افتراضياً `screen_context()` و`study_settings()` و`announcements()`. |
| `context.rs` | تعليمات النظام (مع قائمة الشاشات المتاحة للتنقل بما فيها `announcements`)، إزالة الهوية المتكررة، بناء سياق مختصر ≤ 28,000 حرف لوضع عدم دعم الأدوات. |
| `agent.rs` | حلقة الدور: model ⇄ tools حتى 6 جولات، بث الأحداث، تراجع تلقائي لوضع السياق عند رفض المزوّد للأدوات، إلغاء مع حفظ النص الجزئي، إعادة بناء التاريخ بأمان، وإرفاق سياق الشاشة الحالية في تعليمات النظام (`append_screen_context`، بحد 600 حرف). |
| `events.rs` | `AiEvent` المتدفقة للواجهة (يُسلسل بـ `type` camelCase). |
| `assistant.rs` | `AssistantService`: إعدادات، مفاتيح API، اختبار الاتصال، قوائم الموديلات، المحادثات والرسائل، وتشغيل `run_turn`. |
| `error.rs` | `AiError` برسائل عربية ورمز `code()`. |

### تخزين المحادثات

- `chat_conversations(id, account_id, title, created_at, updated_at)` مرتبطة بالحساب.
- `chat_messages(id, conversation_id, role, content, name, tool_call_id, meta_json, created_at)`
  - `role = user`: نص المستخدم.
  - `role = assistant`: رد نهائي، أو مقدمة/طلب أدوات عند وجود `meta_json.toolCalls`.
  - `role = tool`: نتيجة أداة (`name`, `tool_call_id`)، و`meta_json = { args, ok, summary }`.
- عند حذف حساب تُحذف محادثاته ورسائله (`clear_account_data`).

## cit-mobile (إضافة Tauri محلية لأندرويد)

| الملف | المسؤولية |
| --- | --- |
| `Cargo.toml` + `build.rs` | `tauri-plugin` يربط مشروع Android المكتبة `:cit-mobile` ويصدّر مسارها إلى Gradle؛ الاسم `links = "cit-mobile"`. |
| `src/jni_util.rs` | مساعدات JNI: إرفاق الخيط الحالي بـ JavaVM، حل الصنف عبر `Context.getClassLoader().loadClass` (يعمل من أي خيط أصلي لا من خيط التطبيق فقط). |
| `src/secret_store.rs` | `AndroidSecretStore` ينفّذ `SecretStore` وينادي `app.cit.mobile.SecretStore` (AES-256-GCM بمفتاح Android Keystore + IV عشوائي في SharedPreferences خاصة). |
| `src/android.rs` | `CitMobile<R>` يغلّف `PluginHandle` لأوامر Kotlin غير المتزامنة (`renderPdf`, `openExported`, `shareExported`, طلب أذونات الإشعارات/المنبهات الدقيقة، `exitApp`)، ودوال JNI مباشرة لجدولة المنبهات/WorkManager وإشعارات الاختبار. |
| `src/desktop.rs` | كعبور فارغ لبناء Windows حتى يعتمد `src-tauri` على الحزمة على كل المنصات. |
| Kotlin `CitMobilePlugin` | hooks دورة الحياة: `FLAG_SECURE` عند `onPause`/إزالته عند `onResume`، `NativeBridge.onStop/onResume` للقفل وإعادة الجدولة، زر الرجوع عبر `OnBackPressedCallback`، تسجيل مستمع إذن الإشعارات دون `LifecycleOwner`، و`renderPdf` (WebView → PDF). |
| Kotlin `SecretStore` | `get/set/delete` ثابتة لـ Rust؛ تُعيد `null` بأمان إذا أُبطل مفتاح Keystore. |
| Kotlin `ReminderScheduler` + `ReminderReceiver` | استبدال مجموعة منبهات AlarmManager بدقة (`setExactAndAllowWhileIdle` عند توفر الإذن وإلا `setAndAllowWhileIdle`)، وإلغاء القديمة عبر معرّفاتها المحفوظة؛ مستقبل إشعارات محلي. |
| Kotlin `BackgroundSyncWorker` + `BackgroundSyncScheduler` + `BootReceiver` | عامل WorkManager دوري (كل ساعتين تقريباً مع قيد الشبكة) وعامل فوري بعد الإقلاع/تغيّر الوقت؛ ينادي `NativeBridge.runBackgroundSync(online)` في Rust ثم يطبّق الإشعارات والجدول المستلمين. |
| Kotlin `Notifier` | قناتان (تذكيرات/تحديثات) بإشعارات عامة `VISIBILITY_PUBLIC` وأيقونة إشعار مخصصة. |
| Kotlin `WebViewPdfPrinter` + `CitPrintCallbacks` | يدفع `WebView.createPrintDocumentAdapter` لكتابة PDF مباشرة (بلا حوار الطباعة)؛ استدعاءات `LayoutResultCallback`/`WriteResultCallback` تُنفَّذ عبر أصناف مساعدة في حزمة `android.print` لأن مُنشئيها غير عامين. يستخدم دقة 72dpi (نقاط PDF) حتى لا تُضخَّم الهوامش وتضيق مساحة التخطيط، فيتولّى محرّك الطباعة تخطيط المستند بعرض محتوى A4 الكامل (عمودي/أفقي) دون تغيير viewport التطبيق. |
| Kotlin `PdfPreviewActivity` + `ExportedFiles` + `DownloadsWriter` | معاينة PDF داخل التطبيق عبر `PdfRenderer` مع أزرار مشاركة/فتح، مشاركة/فتح ملفات `cit-exports` عبر FileProvider التطبيق، ونسخ PDF إلى `Downloads/CIT Student` عبر MediaStore (أو مجلد التطبيق على API < 29). تُرسم الصفحات كسولاً حول منطقة التمرير فقط وتُعاد تدوير صور الصفحات البعيدة لتقييد الذاكرة في الملفات الكبيرة، مع `FLAG_SECURE` عند مغادرة النشاط. |
| `NativeBridge` | دوال `external` تُنفَّذ في `src-tauri/src/android_bg.rs`: `onBackground`, `onForeground`, `onBackPressed`, `runBackgroundSync(context, online)`. يُمرَّر `Context` من العامل الخلفي ويُخزَّن مع مؤشر `JavaVM` في `cit-mobile` كمرجع عام (global ref) ليعمل JNI ومخزن الأسرار في عملية باردة بلا Activity (WorkManager/BootReceiver) حيث لا يكون `ndk_context` مهيأً؛ وفي عملية التطبيق العادية يُخزَّن السياق من `ndk_context` أثناء تهيئة الإضافة. |

## src-tauri (Tauri 2 — Windows وأندرويد)

| الملف | المسؤولية |
| --- | --- |
| `lib.rs` | بناء التطبيق: فتح SQLite في `%LOCALAPPDATA%\cit-student-app\cit.db` على Windows أو `files/cit.db` على أندرويد، إنشاء `CitService` و`AssistantService` و`AnnouncementService`، اختيار `WindowsSecretStore`/`AndroidSecretStore`، تهيئة القفل إن وُجد PIN. على Windows: `single-instance` و`notification` و`autostart` وعلبة النظام وحلقة التذكيرات وإخفاء النافذة عند الإغلاق مع تفعيل التذكيرات. على أندرويد: تسجيل `cit_mobile`، مزامنة جدولة WorkManager مع الإعدادات، وتهيئة جدول AlarmManager. |
| `state.rs` | `AppState { cit, assistant, announcements, locked, active_turn, print_ready }` مع أقفال عملية مشتركة (`sync_lock()`/`announcements_lock()`) بين الواجهة والعامل الخلفي؛ `locked` (ذرّي) يرفض أوامر البيانات أثناء قفل PIN، `ActiveTurn { id, cancel }` لدور مساعد واحد، و`print_ready` (قناة `oneshot` على Windows أو هدف طباعة على أندرويد). |
| `commands.rs` | أوامر IPC الرقيقة + بث الأحداث عبر `AppHandle::emit`، مع `ensure_unlocked` لحماية أوامر البيانات أثناء القفل، وأوامر `runtime_info` و`android_request_reminder_permissions` و`android_exit_app`. |
| `backend.rs` | `TauriBackend` ينفّذ `ToolBackend`: `cached_data` من الذاكرة، `sync_now` يبث `sync-event`، `navigate` يبث حدث `navigate`، ويوفّر `screen_context` و`study_settings` و`announcements` (من الذاكرة/المخزن). |
| `calendar.rs` | تصدير الجدول والامتحانات إلى `.ics` في مجلد التصدير (`Documents\CIT Student` على Windows، `cit-exports` الخاص على أندرويد) باسم فريد بلا كتابة فوق الموجود. |
| `reminders.rs` | إعدادات التذكيرات المشتركة + حلقة Windows كل 30 ثانية للفحوص المحلية (محاضرة قبل 10 دقائق، امتحان مساء اليوم السابق من 18:00 وصباح الامتحان من 07:00) ومزامنة خلفية كل ساعة للمنظومة والإعلانات مع كشف التغيّر وإشعارات عامة؛ لا يعمل شيء أثناء القفل، ومنع التكرار بمفاتيح تُنظَّف بعد 30 يوماً، وخط أساس صامت عند أول تشغيل. |
| `schedule.rs` | حساب نقي لجدول تذكيرات أندرويد (نافذة 14 يوماً): محاضرات قبل 10 دقائق، امتحانات 18:00 مساء اليوم السابق و07:00 صباحاً، معرّفات ثابتة FNV-1a ونصوص عامة، واختبارات وحدة. |
| `android_bg.rs` | صادرات JNI لـ `NativeBridge`: `onBackground` يقفل التطبيق فوراً عند وجود PIN ويلغي أي دور مساعد ويبث `app-lock`، `onForeground` يعيد حساب الجدول في خيط خلفي، `onBackPressed` يبث `android-back`، و`runBackgroundSync(online)` يفتح SQLite والأسرار مباشرة في خيط WorkManager، ينفّذ المزامنة الخلفية والكشف عن التغيّر/الإعلانات الجديدة بنصوص عامة، ويعيد JSON (إشعارات + جدول منبهات)، مع `catch_unwind` حول حدود FFI. |
| `security.rs` | قفل PIN الاختياري: تحقق الصيغة (4–8 أرقام)، تجزئة Argon2id بملح عشوائي 32 بايت، تخزين/تحقق/حذف في مخزن النظام (`pin-hash`)، و`SecurityStatus { hasPin, locked }`. |
| `error.rs` | `AppError { code, message }` موحّد للواجهة (من `CoreError`/`AiError`). |
| `update.rs` | التحقق من وجود تحديث: طلب HTTPS عام إلى GitHub Releases API (مهلة 10 ثوانٍ، بلا تحويلات، حد 256KB)، مقارنة إصدارات رقمية، وفتح روابط الإصدارات والملاحظات الثابتة في المتصفح عبر `tauri-plugin-opener`. |
| `pdf.rs` | Windows: نافذة طباعة مخفية + WebView2 `PrintToPdf` إلى `Documents\CIT Student`. أندرويد: `begin_export_pdf` يحجز ملفاً في `cit-exports` ويعيد توكيداً، ثم `print_ready` يدفع WebView الحالي إلى PDF عبر `cit-mobile` ويعيد النتيجة؛ مع التحقق من المسارات وتقييدها بمجلد التصدير. |
| `tauri.conf.json` | النافذة (1280×830، أدنى 960×640)، CSP صارم، أوامر البناء، الأيقونات، `bundle.android.minSdkVersion = 24`، وبيانات حزمة NSIS (تثبيت للمستخدم الحالي، لغتا العربية/الإنجليزية، صور المثبّت من `nsis/`، WebView2 bootstrapper مضمّن، منع التخفيض). |
| `nsis/` | `Arabic.nsh` (رسائل المثبّت العربية مصقولة) و`installer-header.bmp`/`installer-sidebar.bmp` بهوية التطبيق. |
| `../scripts/package.ps1` | سكربت الإصدار: فحوصات ← بناء LTO/NSIS ← (مع `-Android`) بناء APK أندرويد موقّع ← جمع المخرجات في `release\v<version>\` مع `SHA256SUMS.txt`. |
| `../scripts/android-build.ps1` | تهيئة/ترقيع مشروع Gradle المولَّد، توليد أيقونات/شاشة البداية من الشعار، تمرير أسرار التوقيع عبر متغيرات بيئة مؤقتة، بناء APK عالمي للمعماريات الثلاث والتحقق منه. |
| `capabilities/default.json` | صلاحية النافذة الرئيسية (`core:default` فقط). |

### الأوامر

- **الحساب**: `bootstrap` (يعيد `accountId` + `cached` + `locked` دون شبكة)، `get_cached`، `login(studentId, password)` (يستخدم قفل المزامنة ويبث `sync-event`)، `login_saved(accountId)` (دخول بضغطة واحدة لحساب محفوظ عبر كلمة المرور في مخزن النظام؛ يتحقق من صيغة `acc_` + 16 hex)، `sync_now`، `logout`، `list_accounts`، `forget_account(accountId)`.
- **المساعد**: `assistant_state` → `{ settings, hasApiKey, presets }`، `assistant_save_settings`، `assistant_save_api_key` / `assistant_delete_api_key` / `assistant_has_api_key` (تعيد `bool` فقط)، `assistant_test_connection`، `assistant_list_models`، `assistant_list_conversations`، `assistant_conversation_messages` (مع فحص ملكية الحساب)، `assistant_rename_conversation`، `assistant_delete_conversation`، `assistant_active_turn`، `assistant_send(conversationId, text, screenContext)` (سياق الشاشة اختياري)، `assistant_cancel`.
- **الإعلانات**: `announcements_cached` → `{ items, lastCheckedAt }`، `announcements_sync` (محمي بقفل الإعلانات)، `announcements_open(id)` (يفتح صفحة الإعلان الرسمية بعد التحقق من المعرّف).
- **الدراسة**: `study_settings_get` / `study_settings_set` (حد الحرمان)، `absence_report` (تقييم كل مقرر مقابل الحد)، `today_briefing` (ملخص اليوم بتوقيت الجهاز)، `gpa_overview`، `gpa_simulate(selections)`.
- **التقويم**: `calendar_export(kind)` → `{ kind, path, fileName, events }` (`kind`: `timetable` أو `exams`).
- **التذكيرات**: `reminders_settings_get` / `reminders_settings_set` (يحفظ ويطبّق التشغيل التلقائي عبر `autostart`)، `reminder_test` (إشعار تجريبي).
- **القفل (PIN)**: `security_status` → `{ hasPin, locked }`، `security_set_pin(pin, currentPin?)`، `security_clear_pin(pin)`، `security_verify_pin(pin)`، `security_lock`.
- **PDF**: `export_pdf(section, theme)` → `{ path, fileName, section }`، `print_ready(token)` (يستدعيه مستند الطباعة داخل النافذة المخفية)، `open_exported_file(path)` (يفتح PDF داخل `Documents\CIT Student` فقط بعد التحقق من المسار).
- **التحديثات والملاحظات**: `check_update` → `{ available, currentVersion, latestVersion, url }` (يُتجاهل أي خطأ في الواجهة)، `open_latest_release` (يفتح رابط الإصدارات الثابت عبر المتصفح الافتراضي)، `open_feedback` (يفتح رابط الملاحظات الثابت).
- **المنصة وأندرويد**: `runtime_info` → `{ platform, version }`، `begin_export_pdf(section, theme)` → `{ token }`، `share_exported_file(path)`، `android_request_reminder_permissions` → `{ notifications, exactAlarm }`، `android_exit_app`؛ و`print_ready(token)` يعيد `PdfResult | null` (نتيجة أندرويد أو `null` على Windows حيث يُستخدم حدث `oneshot`).

### تصدير PDF (`src-tauri/src/pdf.rs` + `ui/src/lib/components/PrintDoc.svelte`)

1. `export_pdf` يتحقق من الحساب والقسم، ينشئ `token` و`oneshot` في `AppState.print_ready`، ويفتح نافذة **مخفية** (`visible(false)`, `skip_taskbar`, بلا إطارات) بعنوان `print-<8hex>` على `WebviewUrl::App("index.html?print=<section>&token=<token>&theme=<light|dark>")`؛ الثيم هو وضع التطبيق الحالي وقت الضغط على الزر (وإن غاب يُقرأ من `localStorage['cit.theme']` أو تفضيل النظام).
2. في نافذة الطباعة يرى `App.svelte` معامل `print` فيعرض `PrintDoc` فقط (بدون `app.init` ولا واجهة التطبيق)؛ يجلب البيانات عبر `get_cached`، ينتظر الخطوط والصور، ثم ينادي `print_ready(token)`.
3. عند استلام الإشارة يستدعي Rust `WebView2 PrintToPdf` عبر `with_webview` مع `ICoreWebView2Environment6::CreatePrintSettings` (A4، عمودي؛ أفقي للجدول، هوامش مناسبة، طباعة الخلفيات، بلا ترويسة/تذييل المتصفح) ويكتب الملف في `Documents\CIT Student` باسم عربي مفيد مع تفادي التكرار (`(2)`…)، ثم يغلق النافذة ويعيد المسار.
4. `PrintDoc.svelte` مستند مستقل بهوية التطبيق: ترويسة (الشعار + اسم الكلية + عنوان المستند + الفصل)، شريط بيانات الطالب (مع الصورة إن كانت مفعّلة)، محتوى كامل لكل قسم (الملخص والمؤشرات والغياب والبيانات الشخصية، جدول أسبوعي أفقي، الامتحانات، كل المقررات مع الحضور وأعمال الفصل والمحاضرات، كشف الدرجات بكل الفصول، الخطة بحالات عربية، الرسائل، النتيجة/سبب الحجب)، وتذييل. المستند يدعم وضعين بألوان CSS متغيّرة (`.doc` فاتح و`.doc.dark` داكن يطابق الوضع الداكن للتطبيق)؛ في الوضع الداكن تُستخدم صفحة مسماة `@page dark { background: #14171c }` مع `page: dark` على `.doc.dark` لتغطية كامل الصفحة بالخلفية الداكنة مع الطباعة الملونة (`ShouldPrintBackgrounds`).
5. `PdfResultDialog.svelte` يعرض نجاح العملية واسم الملف والمسار مع زر «فتح الملف» (`explorer.exe` على الملف بعد التحقق أنه PDF داخل مجلد التصدير).
6. **على أندرويد** لا تُفتح نافذة مخفية (WebView واحد فقط): `exportPdf` في الواجهة ينادي `begin_export_pdf` فيحجز Rust ملفاً فريداً في `files/cit-exports` ويرجع `token`، فتعرض `App.svelte` `PrintDoc` داخل WebView الحالي مع `themeOverride`؛ بعد الجهوزية تنادي `print_ready(token)` فيشغّل Rust أمر `cit-mobile` ‏`renderPdf` الذي يدفع `PrintDocumentAdapter` للـ WebView ليكتب الملف (A4 عمودي/أفقي) ثم ينسخه Kotlin إلى `Downloads/CIT Student`، ويعيد `PdfResult` لتظهر النافذة نفسها بأزرار «معاينة الملف» (نشاط `PdfPreviewActivity`) و«مشاركة» (قائمة المشاركة عبر FileProvider).

> `assistant_send`: يتحقق من عدم وجود دور نشط، ينشئ `turnId` و`CancellationToken`، يشغّل `run_turn` في مهمة خلفية تحوّل أحداث `mpsc` إلى `assistant-event` بصيغة `{ turnId, event }`، ثم يحرّر الدور النشط.

### الأحداث (Rust ← الواجهة)

| الحدث | الحمولة |
| --- | --- |
| `sync-event` | `SyncEvent` (بدء/انتهاء قسم، إعادة تسجيل دخول، `finished` مع `SyncReport`). |
| `assistant-event` | `{ turnId, event: AiEvent }`. |
| `navigate` | `{ screen, params }` من أداة `navigate`. |
| `tray-sync` | بلا حمولة؛ من عنصر «تحديث البيانات» في قائمة علبة النظام ليطلب من الواجهة تشغيل المزامنة (Windows). |
| `app-lock` | `true`؛ من `NativeBridge.onBackground` على أندرويد عند وجود PIN لتقفل الواجهة فوراً ومسح بياناتها من الذاكرة. |
| `android-back` | `true`؛ من زر الرجوع الأصلي على أندرويد لتطبيق الترتيب المنطقي (نوافذ ← شاشات ← تصغير التطبيق). |

### الأمان في الغلاف

- كلمة المرور ومفتاح API **لا يعودان للواجهة أبداً**؛ الواجهة ترى `hasApiKey: bool` فقط.
- CSP: `default-src 'self'; img-src 'self' data:; font-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src ipc: http://ipc.localhost` — لا سكربتات أو أنماط خارجية، ولا اتصال شبكة من الواجهة (كل الشبكة في Rust).
- `freezePrototype: true` و`dangerousDisableAssetCspModification: false` في `tauri.conf.json`.
- صلاحية واحدة (`core:default`) للنافذة الرئيسية ونوافذ الطباعة المخفية (`print-*`)؛ لا وصول لنظام الملفات أو الصدفة من الواجهة.
- تحقق من المدخلات في الأوامر: حدود رقم القيد/كلمة المرور/نص الرسالة، مفتاح API سطر واحد ≤ 4096 بايت، وصيغة `account_id` قبل `login_saved`/`forget_account`.
- `open_exported_file` لا يفتح إلا ملف PDF موجوداً فعلياً (بعد `canonicalize`) داخل `Documents\CIT Student`.
- صورة الطالب تُعرض كـ `data:` URL من الذاكرة المحلية فقط.
- أوامر البيانات تتحقق من `ensure_unlocked` أولاً، و`locked` يبدأ مفعّلاً عند الإقلاع إن وُجد PIN في مخزن النظام.

### ضوابط الأمان

التفاصيل الكاملة في [SECURITY.md](SECURITY.md). باختصار: حدود أحجام الاستجابات في `cit-core` و`cit-ai`
(صفحات 4MB، صورة 5MB مع قائمة أنواع مسموحة، JSON 8MB، رسالة خطأ 64KB، سطر SSE 1MB، إجمالي بث 32MB،
قائمة موديلات ≤ 1000)، تحقق صارم من عناوين Base URL (HTTPS/محلي فقط، بلا `user:pass@` أو استعلام)،
تنقية الكوكي، حدود الرسائل (8000 حرف) والعناوين (120) والإعدادات (providerId/baseUrl/model/models)،
تصفير مفاتيح API عند إسقاط `AiClient`، وتنقية/تصفير كلمة المرور في `sign_in_saved`.

## الواجهة (`ui/` — Svelte 5 + TypeScript)

- `src/lib/api.ts`: أغلفة `invoke`/`listen` مطبوعة الأنواع + `ApiError` + وضع معاينة تطويري (`?mock=1`).
- `src/lib/mock.ts`: backend وهمي **للتطوير فقط** (بيانات مجهّلة مولّدة من `cit-cli dump`) يُستبعد بالكامل من بناء الإنتاج؛ يُستخدم لمعاينة أي شاشة عبر `http://localhost:1420/?mock=1&screen=...&theme=...` (مثلاً عبر Edge بلا واجهة)، ويدعم `&lock=1` (بدء مقفل) و`&pin=1` (PIN مضبوط بلا قفل) ويشمل أوامر 1.2.0 و1.3.0 كلها (الإعلانات، الحرمان، اليوم، المعدل، التقويم، التذكيرات، القفل، الملاحظات، PDF/المشاركة، معلومات المنصة).
- `src/lib/types.ts`: مرايا TypeScript لكل عقود JSON (camelCase)، بما فيها أنواع 1.2.0 و1.3.0 (`Announcement`, `AbsenceReport`, `TodayBriefing`, `GpaOverview`, `GpaSimulation`, `RemindersSettings`, `SecurityStatus`, `CalendarExportResult`, `RuntimeInfo`, `ExportTicket`, `ReminderPermissionResult`).
- `src/lib/stores/app.svelte.ts`: واجهة `app` المفوّضة ومنسّق الأحداث: الحساب، `CachedData`، المزامنة الحية (`live`, `syncRunning`, `syncError`)، التنقّل (بما فيه شاشة `announcements`)، النافذة العائمة للمساعد (`chatOpen` + `expandChat`/`collapseChat`)، التنبيهات، `loginSaved`، و`courseFocus`/`timetableFocus` لطلبات أداة `navigate` (`navigate(screen="chat")` يفتح النافذة العائمة)، إعدادات الدراسة وحد الحرمان وتقرير الغياب، ملخص اليوم، المعدل والمحاكاة، إعدادات التذكيرات، حالة القفل وPIN (`locked`, `hasPin`, `screenContext()`)، البحث السريع، وتصدير التقويم. الحالة مفصولة إلى وحدات: `preferences.svelte.ts` (المظهر `localStorage['cit.theme']`، حجم الواجهة `localStorage['cit.uiScale']` مع `public/ui-scale.js`، الصورة، التحديثات)، `announcements.svelte.ts`، و`export.svelte.ts` (PDF والتقويم)، مع الإبقاء على واجهة `app` نفسها للمكوّنات.
- `src/lib/stores/aiSettingsDraft.svelte.ts`: مسودة إعدادات المساعد ومنطق الحفظ/الاختبار/جلب الموديلات واختيار المزوّد، مستخرجة من `Settings.svelte`.
- `src/lib/components/Settings*.svelte`: `Settings.svelte` (الحساب والمظهر والدراسة والخصوصية وقائمة الجوال) مع مكوّنات فرعية مستقلة للحالة والأنماط: `SettingsAssistant.svelte` (المساعد)، `SettingsReminders.svelte` (التذكيرات والتشغيل التلقائي)، و`SettingsPin.svelte` (قفل PIN).
- `src/lib/a11y/overlay.ts`: إدارة الحوارات والطبقات (نقل إلى حاوية فوق `<body>`، حصر التركيز، Escape للطبقة العليا، إعادة التركيز، وعزل الخلفية بـ `inert`).
- `src/lib/search.ts`: فهرسة وبحث محلي نقي (شاشات، مقررات، إعلانات، إجراءات) مع تطبيع عربي وتصنيفات عربية، بلا أي طلب شبكة.
- `src/lib/stores/assistant.svelte.ts`: الإعدادات والمحادثات والخط الزمني (`user | assistant | tool | error`)، وتحويل صفوف التخزين إلى خط زمني (`messagesToTimeline`)، ومخفّض أحداث البث (`handleEvent`)، وإرسال `screenContext` مع الرسالة. `AssistantMessage.svelte` يعرض عنصر الخط الزمني وأنماط الرسائل والأدوات والأخطاء (بما فيها التنسيق المضغوط) بشكل مستقل عن `Assistant.svelte`.
- `src/lib/format.ts`: تنسيق التواريخ/الأرقام العربية و`modelDisplayName(id)` لعرض أسماء الموديلات بشكل مقروء (مثل `deepseek-v4.1-flash:free` → «DeepSeek V4.1 Flash (مجاني)»)، وتسميات الأدوات `TOOL_LABELS` ومستويات الحرمان `ABSENCE_LEVEL_LABELS` وتنسيق تاريخ الإعلانات.
- `src/App.svelte`: الهيكل (شريط جانبي RTL + شريط علوي + محتوى + زر/نافذة المساعد العائمة)؛ عند الإقلاع `bootstrap` ثم مزامنة خلفية إن وُجد حساب، وشاشة `LockScreen` قبل الدخول/الهيكل عند القفل، وتركيب `QuickSearch`/`CalendarDialog`، واختصارات لوحة المفاتيح (`Alt` + `1`…`9` للشاشات، `Ctrl+K` للبحث السريع، `Esc` لإغلاق البحث أو نافذة المساعد). على الشاشات الضيقة (`app.isMobile`، أقل من 900px) يُستبدل الشريط الجانبي بـ `BottomNav` (الرئيسية/الجدول/الامتحانات/المزيد) و`MoreSheet`، ويُعرض `PrintDoc` داخل WebView أثناء التصدير على أندرويد، ويُستمع لحدثَي `app-lock`/`android-back` و`cit-back` لإغلاق صفحات الإعدادات الفرعية والدرج.
- `public/webview-gate.js` + `main.ts`: بوابة توافق تُحمَّل قبل حزمة التطبيق (CSP-safe)؛ إن لم يدعم WebView كلاً من `color-mix()` و`100dvh` تعرض شاشة عربية تطلب تحديث Android System WebView إلى 111+ وتمنع تركيب التطبيق. `public/ui-scale.js` يطبّق حجم الواجهة قبل أول رسم.
- مكوّنات 1.3.0 للجوال: `BottomNav.svelte` (4 تبويبات + المزيد مع مؤشرات حالة الأقسام)، `MoreSheet.svelte` (ورقة سفلية بباقي الشاشات والمظهر والقفل والتحديث)، `AssistantWidget` يعرض زراً عائلاً دائرياً يفتح المساعد بملء الشاشة على الجوال، `Assistant` يضيف درج محادثات منزلق على الجوال، `Timetable` يعرض بطاقات يومية على الجوال بدل الشبكة الأفقية، و`Settings` يعرض قائمة أقسام ثم صفحة لكل قسم مع زر رجوع. `app.css` يكبّر خط Tajawal ويضبط الحشوات واللمس وأمان `env(safe-area-inset-*)`، ويحوّل `.table-cards` الجداول إلى بطاقات على الجوال، ويطبّق `zoom: var(--ui-scale)` مع استثناء `print-mode`، و`index.html` يحمل `viewport-fit=cover` و`ui-scale.js`.
- الشاشات: `Login` (مع حسابات محفوظة قابلة للضغط للدخول الفوري), `Dashboard` (شريط «اليوم»، بطاقة الغياب والحرمان، بطاقة آخر إعلانين بعد الدخول), `Timetable` (الأيام عموداً يميناً والأوقات صفاً علوياً + تصدير `.ics`), `Exams` (+ تصدير `.ics`), `Courses` (قائمة/تفاصيل + تبويبات محاضرات/حضور/أعمال الفصل + تركيز المقرر من المساعد + حالة الحرمان والساعات المتبقية وشارة الحد)، `Transcript` (مع `GpaTools`: رسم SVG للمعدل وحاسبة «ماذا لو»), `Plan` (تصفية الكل/متاح/غير متاح/منجز + حالات عربية + متطلب سابق للمقررات المغلقة), `Contact`, `Result`, `Announcements` (بحث وتصنيف وتفاصيل كاملة ومزامنة ونسخة دون إنترنت), `Assistant` (يدعم وضعاً كاملاً ووضعاً مدمجاً للنافذة العائمة مع قائمة محادثات منسدلة), `AssistantWidget` (الزر العائم أسفل يسار الشاشة + النافذة الصغيرة **القابلة للتحجيم** من الأعلى/اليمين/الزاوية عبر Pointer Events مع حفظ الحجم في `localStorage['cit.chatSize']`), `Settings` (الحساب، المظهر + حجم الواجهة + إظهار الصورة، المساعد بمُحدِّد مزوّد ومُنتقي موديل بالأسماء المعروضة، الدراسة وحد الحرمان، التذكيرات والتشغيل التلقائي، قفل PIN، زر الملاحظات، الخصوصية، الاختصارات), `LockScreen` (لوحة أرقام للقفل), `QuickSearch` (لوحة `Ctrl+K`), `CalendarDialog` (نتيجة تصدير `.ics`), `PrintDoc` + `PdfResultDialog` (مستند الطباعة ونافذة نجاح التصدير).
- `Topbar.svelte`: زر البحث السريع (بديل `Ctrl+K`)، وزر «حفظ PDF» للشاشات المدعومة (حالة تحميل أثناء الإنشاء)، وزر تصدير `.ics` في شاشتي الجدول والامتحانات، وزر «إصدار جديد» عند توفّر تحديث (فتح صفحة التنزيل أو الإخفاء).
- الحركات: انتقال `view-in` خفيف عند تغيير الشاشة (عبر `{#key app.screen}`)، `pop-in` للنافذة العائمة، حركة بطاقات المؤشرات عند المرور، واحترام `prefers-reduced-motion`.
- الأمان في العرض: `renderMarkdown` يهرّب HTML أولاً ثم يبني Markdown محدوداً (لا روابط قابلة للنقر)، ولا تُستخدم أي موارد خارجية؛ خط Tajawal والأيقونات محلية.
- كل الشاشات تعمل بوضعين فاتح/داكن (متغيّرات CSS في `app.css`: `--hero-*` للبطاقات المميزة، `--side-*` للشريط الجانبي، `--login-*`، `--toast-*`)؛ الوضع الفاتح فاتح بالكامل (شريط جانبي فاتح وبطاقات دافئة) والداكن رمادي داكن بهوية برتقالية.

## تدفق فتح التطبيق

1. `app.init()`: يستمع لأحداث `sync-event`/`assistant-event`/`navigate`/`tray-sync` ثم ينادي `bootstrap()` (قراءة `startup_state()` من SQLite دون شبكة، مع `locked`)؛ إن كان التطبيق مقفلاً يُعرض `LockScreen` وحده حتى إدخال PIN الصحيح.
2. بعد فتح القفل (أو إن لم يكن هناك PIN): يعرض البيانات المحفوظة فوراً (مع الإعلانات المخزّنة)، وإن وُجد حساب محفوظ يُشغّل `assistant.init()` و`syncNow()` في الخلفية مع بث `SyncEvent`، وتُحدَّث الإعلانات في الخلفية أيضاً.
3. عند `finished`: تُحدَّث `CachedData` من قاعدة البيانات؛ وعند الفشل (دون إنترنت) تبقى البيانات المعروضة مع مؤشر "آخر تحديث" وحالة كل قسم في الشريط الجانبي/الإعدادات.
4. إن لم يوجد حساب محفوظ: شاشة الدخول + قائمة الحسابات المحفوظة على الجهاز (بطاقات الإعلانات والغياب لا تظهر قبل الدخول).
5. حلقة التذكيرات الخلفية (في Rust) تعمل كل 30 ثانية إن فُعّلت: مزامنة خلفية كل ساعة عند الحاجة، ثم فحوص المحاضرات والامتحانات المحلية، ولا تفعل شيئاً أثناء القفل.

## قرارات تصميمية

- **HTTP مباشر + تحليل HTML** بدل webview مضمّن: أخفّ، أسرع، آمن، ويعمل دون فتح نافذة متصفح.
- **Rust للأدوات والحسابات**: النموذج لا يحسب تواريخ/نسب بنفسه؛ يستلم حقائق جاهزة.
- **لا أدوات كتابة**: تقليل المخاطر إلى الحد الأدنى في الإصدارات الحالية.
- **معرّفات الأقسام والأخطاء ثابتة إنجليزية** (`dashboard`, `network`, ...) والرسائل عربية للعرض.
