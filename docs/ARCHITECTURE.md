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
              erp.cit.edu.ly (HTTPS)                        أي مزوّد OpenAI-compatible (HTTPS)
```

`cit-core` و`cit-ai` مستقلان تماماً عن Tauri ويمكن تشغيلهما من `cit-cli` والاختبارات.

## cit-core

| الملف | المسؤولية |
| --- | --- |
| `client.rs` | `CitClient`: جلسة HTTP للمنظومة، تسجيل الدخول/الخروج، جلب الصفحات، فحص `result.php`، جلب الصورة الشخصية. يفرض HTTPS ومضيف `erp.cit.edu.ly`، لا يتبع التحويلات تلقائياً، ويطبّق فاصلاً زمنياً بين الطلبات. |
| `models/` | بنى البيانات (`Dashboard`, `Timetable`, `ExamSchedule`, `CoursesPage`, `Transcript`, `RequiredPlan`, `ContactPage`, `GenericPage`) بصيغة camelCase وسمة `#[serde(default)]` لتحمّل تطوّر المخطط. |
| `parsers/` | محلّلات HTML لكل صفحة، مختبرة على fixtures حقيقية مجهّلة. |
| `store.rs` | SQLite (WAL) عبر `rusqlite`: `meta`, `accounts`, `snapshots`, `section_status`, `photos`, `settings`, `chat_conversations`, `chat_messages`. |
| `sync.rs` | `SyncEngine`: جلب كل الأقسام الثمانية بالتوازي المنطقي مع حالات لكل قسم، إعادة تسجيل دخول واحدة عند انتهاء الجلسة، إيقاف مبكر عند انقطاع الشبكة. |
| `secrets.rs` | `SecretStore` + `WindowsSecretStore` (Windows Credential Manager) + `MemorySecretStore` للاختبارات. `Credentials` تُصفَّر من الذاكرة عند الإسقاط (`zeroize`). |
| `service.rs` | `CitService`: واجهة عالية المستوى (`sign_in`, `sync_last`, `sync_now`, `cached_data`, `startup_state`, `sign_out`, `forget_account`, حفظ/قراءة مفتاح AI). |
| `error.rs` | `CoreError` برسائل عربية مناسبة للمستخدم ورمز ثابت `code()`. |

### مفاتيح الأسرار

اسم الخدمة في Windows Credential Manager: `cit-student-app`، والمفاتيح:

- `erp-password:{account_id}` — كلمة مرور المنظومة (لإعادة تسجيل الدخول التلقائي).
- `erp-session:{account_id}` — كوكي جلسة `PHPSESSID`.
- `ai-api-key:{provider_id}` — مفتاح مزوّد الذكاء الاصطناعي.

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
| `tools.rs` | `ToolEngine` + `ToolBackend`: 11 أداة قراءة/تحديث/تنقل (واحدة إضافية اختيارية لرسائل التواصل)، وبناء الأشكال المضغوطة (`shape_*`) مع الحسابات في Rust. |
| `context.rs` | تعليمات النظام، إزالة الهوية المتكررة، بناء سياق مختصر ≤ 28,000 حرف لوضع عدم دعم الأدوات. |
| `agent.rs` | حلقة الدور: model ⇄ tools حتى 6 جولات، بث الأحداث، تراجع تلقائي لوضع السياق عند رفض المزوّد للأدوات، إلغاء مع حفظ النص الجزئي، وإعادة بناء التاريخ بأمان. |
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

## src-tauri (Tauri 2)

| الملف | المسؤولية |
| --- | --- |
| `lib.rs` | بناء التطبيق: فتح SQLite في `%LOCALAPPDATA%\cit-student-app\cit.db`، إنشاء `CitService` و`AssistantService`، وتسجيل الأوامر. |
| `state.rs` | `AppState { cit, assistant, sync_lock, active_turn, print_ready }`: قفل مزامنة واحد يمنع تداخل `login`/`sync_now` (حتى عند استدعائه من أداة المساعد)، و`ActiveTurn { id, cancel }` لدور مساعد واحد في كل مرة، و`print_ready` لقناة تزامن نافذة الطباعة المخفية. |
| `commands.rs` | أوامر IPC الرقيقة + بث الأحداث عبر `AppHandle::emit`. |
| `backend.rs` | `TauriBackend` ينفّذ `ToolBackend`: `cached_data` من الذاكرة، `sync_now` يبث `sync-event`، و`navigate` يبث حدث `navigate`. |
| `error.rs` | `AppError { code, message }` موحّد للواجهة (من `CoreError`/`AiError`). |
| `update.rs` | التحقق من وجود تحديث: طلب HTTPS عام إلى GitHub Releases API (مهلة 10 ثوانٍ، بلا تحويلات، حد 256KB)، مقارنة إصدارات رقمية، و`open_latest_release` يفتح رابط الإصدارات الثابت في المتصفح. |
| `tauri.conf.json` | النافذة (1280×830، أدنى 960×640)، CSP صارم، أوامر البناء، الأيقونات، وبيانات حزمة NSIS (تثبيت للمستخدم الحالي، لغتا العربية/الإنجليزية، صور المثبّت من `nsis/`، WebView2 bootstrapper مضمّن، منع التخفيض). |
| `nsis/` | `Arabic.nsh` (رسائل المثبّت العربية مصقولة) و`installer-header.bmp`/`installer-sidebar.bmp` بهوية التطبيق. |
| `../scripts/package.ps1` | سكربت الإصدار: فحوصات ← بناء LTO/NSIS ← جمع المخرجات في `release\v<version>\` مع `SHA256SUMS.txt`. |
| `capabilities/default.json` | صلاحية النافذة الرئيسية (`core:default` فقط). |

### الأوامر

- **الحساب**: `bootstrap` (يعيد `accountId` + `cached` دون شبكة)، `get_cached`، `login(studentId, password)` (يستخدم قفل المزامنة ويبث `sync-event`)، `login_saved(accountId)` (دخول بضغطة واحدة لحساب محفوظ عبر كلمة المرور في مخزن النظام؛ يتحقق من صيغة `acc_` + 16 hex)، `sync_now`، `logout`، `list_accounts`، `forget_account(accountId)`.
- **المساعد**: `assistant_state` → `{ settings, hasApiKey, presets }`، `assistant_save_settings`، `assistant_save_api_key` / `assistant_delete_api_key` / `assistant_has_api_key` (تعيد `bool` فقط)، `assistant_test_connection`، `assistant_list_models`، `assistant_list_conversations`، `assistant_conversation_messages` (مع فحص ملكية الحساب)، `assistant_rename_conversation`، `assistant_delete_conversation`، `assistant_active_turn`، `assistant_send`، `assistant_cancel`.
- **PDF**: `export_pdf(section, theme)` → `{ path, fileName, section }`، `print_ready(token)` (يستدعيه مستند الطباعة داخل النافذة المخفية)، `open_exported_file(path)` (يفتح PDF داخل `Documents\CIT Student` فقط بعد التحقق من المسار).
- **التحديثات**: `check_update` → `{ available, currentVersion, latestVersion, url }` (يُتجاهل أي خطأ في الواجهة)، `open_latest_release` (يفتح رابط الإصدارات الثابت عبر المتصفح الافتراضي).

### تصدير PDF (`src-tauri/src/pdf.rs` + `ui/src/lib/components/PrintDoc.svelte`)

1. `export_pdf` يتحقق من الحساب والقسم، ينشئ `token` و`oneshot` في `AppState.print_ready`، ويفتح نافذة **مخفية** (`visible(false)`, `skip_taskbar`, بلا إطارات) بعنوان `print-<8hex>` على `WebviewUrl::App("index.html?print=<section>&token=<token>&theme=<light|dark>")`؛ الثيم هو وضع التطبيق الحالي وقت الضغط على الزر (وإن غاب يُقرأ من `localStorage['cit.theme']` أو تفضيل النظام).
2. في نافذة الطباعة يرى `App.svelte` معامل `print` فيعرض `PrintDoc` فقط (بدون `app.init` ولا واجهة التطبيق)؛ يجلب البيانات عبر `get_cached`، ينتظر الخطوط والصور، ثم ينادي `print_ready(token)`.
3. عند استلام الإشارة يستدعي Rust `WebView2 PrintToPdf` عبر `with_webview` مع `ICoreWebView2Environment6::CreatePrintSettings` (A4، عمودي؛ أفقي للجدول، هوامش مناسبة، طباعة الخلفيات، بلا ترويسة/تذييل المتصفح) ويكتب الملف في `Documents\CIT Student` باسم عربي مفيد مع تفادي التكرار (`(2)`…)، ثم يغلق النافذة ويعيد المسار.
4. `PrintDoc.svelte` مستند مستقل بهوية التطبيق: ترويسة (الشعار + اسم الكلية + عنوان المستند + الفصل)، شريط بيانات الطالب (مع الصورة إن كانت مفعّلة)، محتوى كامل لكل قسم (الملخص والمؤشرات والغياب والبيانات الشخصية، جدول أسبوعي أفقي، الامتحانات، كل المقررات مع الحضور وأعمال الفصل والمحاضرات، كشف الدرجات بكل الفصول، الخطة بحالات عربية، الرسائل، النتيجة/سبب الحجب)، وتذييل. المستند يدعم وضعين بألوان CSS متغيّرة (`.doc` فاتح و`.doc.dark` داكن يطابق الوضع الداكن للتطبيق)؛ في الوضع الداكن تُستخدم صفحة مسماة `@page dark { background: #14171c }` مع `page: dark` على `.doc.dark` لتغطية كامل الصفحة بالخلفية الداكنة مع الطباعة الملونة (`ShouldPrintBackgrounds`).
5. `PdfResultDialog.svelte` يعرض نجاح العملية واسم الملف والمسار مع زر «فتح الملف» (`explorer.exe` على الملف بعد التحقق أنه PDF داخل مجلد التصدير).

> `assistant_send`: يتحقق من عدم وجود دور نشط، ينشئ `turnId` و`CancellationToken`، يشغّل `run_turn` في مهمة خلفية تحوّل أحداث `mpsc` إلى `assistant-event` بصيغة `{ turnId, event }`، ثم يحرّر الدور النشط.

### الأحداث (Rust ← الواجهة)

| الحدث | الحمولة |
| --- | --- |
| `sync-event` | `SyncEvent` (بدء/انتهاء قسم، إعادة تسجيل دخول، `finished` مع `SyncReport`). |
| `assistant-event` | `{ turnId, event: AiEvent }`. |
| `navigate` | `{ screen, params }` من أداة `navigate`. |

### الأمان في الغلاف

- كلمة المرور ومفتاح API **لا يعودان للواجهة أبداً**؛ الواجهة ترى `hasApiKey: bool` فقط.
- CSP: `default-src 'self'; img-src 'self' data:; font-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src ipc: http://ipc.localhost` — لا سكربتات أو أنماط خارجية، ولا اتصال شبكة من الواجهة (كل الشبكة في Rust).
- `freezePrototype: true` و`dangerousDisableAssetCspModification: false` في `tauri.conf.json`.
- صلاحية واحدة (`core:default`) للنافذة الرئيسية ونوافذ الطباعة المخفية (`print-*`)؛ لا وصول لنظام الملفات أو الصدفة من الواجهة.
- تحقق من المدخلات في الأوامر: حدود رقم القيد/كلمة المرور/نص الرسالة، مفتاح API سطر واحد ≤ 4096 بايت، وصيغة `account_id` قبل `login_saved`/`forget_account`.
- `open_exported_file` لا يفتح إلا ملف PDF موجوداً فعلياً (بعد `canonicalize`) داخل `Documents\CIT Student`.
- صورة الطالب تُعرض كـ `data:` URL من الذاكرة المحلية فقط.

### ضوابط الأمان

التفاصيل الكاملة في [SECURITY.md](SECURITY.md). باختصار: حدود أحجام الاستجابات في `cit-core` و`cit-ai`
(صفحات 4MB، صورة 5MB مع قائمة أنواع مسموحة، JSON 8MB، رسالة خطأ 64KB، سطر SSE 1MB، إجمالي بث 32MB،
قائمة موديلات ≤ 1000)، تحقق صارم من عناوين Base URL (HTTPS/محلي فقط، بلا `user:pass@` أو استعلام)،
تنقية الكوكي، حدود الرسائل (8000 حرف) والعناوين (120) والإعدادات (providerId/baseUrl/model/models)،
تصفير مفاتيح API عند إسقاط `AiClient`، وتنقية/تصفير كلمة المرور في `sign_in_saved`.

## الواجهة (`ui/` — Svelte 5 + TypeScript)

- `src/lib/api.ts`: أغلفة `invoke`/`listen` مطبوعة الأنواع + `ApiError` + وضع معاينة تطويري (`?mock=1`).
- `src/lib/mock.ts`: backend وهمي **للتطوير فقط** (بيانات مجهّلة مولّدة من `cit-cli dump`) يُستبعد بالكامل من بناء الإنتاج؛ يُستخدم لمعاينة أي شاشة عبر `http://localhost:1420/?mock=1&screen=...&theme=...` (مثلاً عبر Edge بلا واجهة).
- `src/lib/types.ts`: مرايا TypeScript لكل عقود JSON (camelCase).
- `src/lib/stores/app.svelte.ts`: الحساب، `CachedData`، المزامنة الحية (`live`, `syncRunning`, `syncError`)، التنقّل، المظهر (`localStorage['cit.theme']`)، إظهار الصورة (`localStorage['cit.showPhoto']`، يُطبَّق عبر `data-photo`)، التحقق من التحديثات (`cit.checkUpdates`، `cit.dismissedUpdate`)، النافذة العائمة للمساعد (`chatOpen` + `expandChat`/`collapseChat`)، التنبيهات، `loginSaved`، و`courseFocus`/`timetableFocus` لطلبات أداة `navigate` (`navigate(screen="chat")` يفتح النافذة العائمة).
- `src/lib/stores/assistant.svelte.ts`: الإعدادات والمحادثات والخط الزمني (`user | assistant | tool | error`)، وتحويل صفوف التخزين إلى خط زمني (`messagesToTimeline`)، ومخفّض أحداث البث (`handleEvent`).
- `src/lib/format.ts`: تنسيق التواريخ/الأرقام العربية و`modelDisplayName(id)` لعرض أسماء الموديلات بشكل مقروء (مثل `deepseek-v4.1-flash:free` → «DeepSeek V4.1 Flash (مجاني)»).
- `src/App.svelte`: الهيكل (شريط جانبي RTL + شريط علوي + محتوى + زر/نافذة المساعد العائمة)؛ عند الإقلاع `bootstrap` ثم مزامنة خلفية إن وُجد حساب، واختصارات لوحة المفاتيح (`Alt` + `1`…`8` للشاشات، `Esc` لإغلاق نافذة المساعد).
- الشاشات: `Login` (مع حسابات محفوظة قابلة للضغط للدخول الفوري), `Dashboard`, `Timetable` (الأيام عموداً يميناً والأوقات صفاً علوياً), `Exams`, `Courses` (قائمة/تفاصيل + تبويبات محاضرات/حضور/أعمال الفصل + تركيز المقرر من المساعد)، `Transcript`, `Plan` (تصفية الكل/متاح/غير متاح/منجز + حالات عربية + متطلب سابق للمقررات المغلقة), `Contact`, `Result`, `Assistant` (يدعم وضعاً كاملاً ووضعاً مدمجاً للنافذة العائمة مع قائمة محادثات منسدلة), `AssistantWidget` (الزر العائم أسفل يسار الشاشة + النافذة الصغيرة **القابلة للتحجيم** من الأعلى/اليمين/الزاوية عبر Pointer Events مع حفظ الحجم في `localStorage['cit.chatSize']`), `Settings` (الحساب، المظهر + إظهار الصورة، المساعد بمُحدِّد مزوّد ومُنتقي موديل بالأسماء المعروضة، الخصوصية), `PrintDoc` + `PdfResultDialog` (مستند الطباعة ونافذة نجاح التصدير).
- `Topbar.svelte`: زر «حفظ PDF» بجانب عنوان الشاشة للشاشات المدعومة (حالة تحميل أثناء الإنشاء)، وزر «إصدار جديد» عند توفّر تحديث (فتح صفحة التنزيل أو الإخفاء).
- الحركات: انتقال `view-in` خفيف عند تغيير الشاشة (عبر `{#key app.screen}`)، `pop-in` للنافذة العائمة، حركة بطاقات المؤشرات عند المرور، واحترام `prefers-reduced-motion`.
- الأمان في العرض: `renderMarkdown` يهرّب HTML أولاً ثم يبني Markdown محدوداً (لا روابط قابلة للنقر)، ولا تُستخدم أي موارد خارجية؛ خط Tajawal والأيقونات محلية.
- كل الشاشات تعمل بوضعين فاتح/داكن (متغيّرات CSS في `app.css`: `--hero-*` للبطاقات المميزة، `--side-*` للشريط الجانبي، `--login-*`، `--toast-*`)؛ الوضع الفاتح فاتح بالكامل (شريط جانبي فاتح وبطاقات دافئة) والداكن رمادي داكن بهوية برتقالية.

## تدفق فتح التطبيق

1. `app.init()`: يستمع لأحداث `sync-event`/`assistant-event`/`navigate` ثم ينادي `bootstrap()` (قراءة `startup_state()` من SQLite دون شبكة) ويعرض البيانات المحفوظة فوراً.
2. إن وُجد حساب محفوظ: `assistant.init()` (إعدادات المساعد + المحادثات) ثم `syncNow()` في الخلفية مع بث `SyncEvent` لتحديث الأقسام شيئاً فشيئاً.
3. عند `finished`: تُحدَّث `CachedData` من قاعدة البيانات؛ وعند الفشل (دون إنترنت) تبقى البيانات المعروضة مع مؤشر "آخر تحديث" وحالة كل قسم في الشريط الجانبي/الإعدادات.
4. إن لم يوجد حساب محفوظ: شاشة الدخول + قائمة الحسابات المحفوظة على الجهاز.

## قرارات تصميمية

- **HTTP مباشر + تحليل HTML** بدل webview مضمّن: أخفّ، أسرع، آمن، ويعمل دون فتح نافذة متصفح.
- **Rust للأدوات والحسابات**: النموذج لا يحسب تواريخ/نسب بنفسه؛ يستلم حقائق جاهزة.
- **لا أدوات كتابة**: تقليل المخاطر إلى الحد الأدنى في الإصدارات الحالية.
- **معرّفات الأقسام والأخطاء ثابتة إنجليزية** (`dashboard`, `network`, ...) والرسائل عربية للعرض.
