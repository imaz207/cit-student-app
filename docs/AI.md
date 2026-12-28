# المساعد الذكي (`cit-ai`)

## المزوّد

أي خدمة متوافقة مع OpenAI:

- `POST {base_url}/chat/completions` (يدعم `stream: true` عبر SSE؛ ويُقبل رد JSON عادي أيضاً).
- `GET {base_url}/models` (اختياري؛ إن لم يوجد يُختبر الاتصال بطلب محادثة صغير).

### إعدادات جاهزة

| id | ملاحظات |
| --- | --- |
| `token-harbor` | الافتراضي. يحتاج من المستخدم: Base URL والموديل والمفتاح. |
| `openai-compatible` | لأي مزوّد متوافق (OpenRouter، Groq، Together، Ollama…). |
| `openai` | OpenAI الرسمي: `https://api.openai.com/v1`، الموديل الافتراضي `gpt-4o-mini`. |

### قواعد Base URL

- يجب أن يبدأ بـ `https://` (يُسمح بـ `http://` فقط لـ `localhost` / `127.0.0.1` / `::1` لتجارب محلية).
- تُزال الشرطة المائلة الأخيرة ولاحقة `/chat/completions` أو `/models` تلقائياً، فلا يهم إن لصق المستخدم العنوان الكامل.
- لا يُسمح بمعاملات استعلام أو أجزاء `#`.
- التحويلات (redirects) لا تُتبَّع أبداً كي لا يتسرب مفتاح API.

### مفاتيح API

تُخزَّن في Windows Credential Manager تحت `ai-api-key:{provider_id}` — أي أن لكل مزوّد مفتاحه المستقل.
لا تُعاد للواجهة أبداً؛ الواجهة ترى فقط `has_key: bool` ونتيجة الاختبار.

## الإعدادات (`AiSettings`)

تُخزَّن في SQLite (`settings` ← `ai.settings`) بصيغة camelCase:

| الحقل | المعنى |
| --- | --- |
| `providerId`, `baseUrl`, `model` | بيانات المزوّد. |
| `toolMode` | `auto` (افتراضي) / `on` / `off`. |
| `includeContact` | إشراك رسائل التواصل (افتراضي `false`). |
| `redactPersonal` | إخفاء الهوية (افتراضي `true`). |
| `customInstructions` | تعليمات إضافية اختيارية (حتى 2000 حرف). |
| `models` | قائمة الموديلات المكتشفة من `/models` (ذاكرة مؤقتة). |
| `supportsTools` | `null` غير معروف، `true` نجحت الأدوات، `false` رفض المزوّد الأدوات (يُتعلم تلقائياً في وضع `auto`). |

## الأدوات

تُنفَّذ كلها في Rust وتُرجع JSON صغيراً منظمًا + ملخصاً عربياً لبطاقة الأداة. النموذج لا يحتاج حساب أي شيء.

| الأداة | الوسائط | الوصف |
| --- | --- | --- |
| `get_overview` | — | ملخص شامل (الفصل، المؤشرات، المقررات، أقرب امتحان، كشف الدرجات، الخطة، حالة كل قسم). |
| `get_timetable` | `day?` | الجدول الأسبوعي أو ليوم واحد (مطابقة عربية متسامحة: الهمزات/التاء المربوطة/الأرقام). |
| `get_exams` | — | مواعيد الامتحانات مرتبة مع `daysUntil` و`countdown` عربي محسوب في الخادم و`nextExam`. |
| `list_courses` | — | المقررات مع الوحدات والمجموعات وملخص الحضور والمحاضرات وأعمال الفصل. |
| `get_attendance` | `course?` | الحضور/الغياب لكل المقررات أو لمقرر واحد (مع المحاضرات الغائبة). |
| `get_lectures` | `course`, `filter?` | محاضرات مقرر؛ `filter`: `all` / `present` / `absent` / `upcoming`. |
| `get_coursework` | `course?` | بنود أعمال الفصل ودرجاتها ومجموعها ونسبتها. |
| `get_transcript` | — | كشف الدرجات الكامل مع الملخص والملاحظات. |
| `get_plan` | — | الخطة الدراسية (المقررات المطلوبة) ونسبة الإنجاز. |
| `get_contact_messages` | — | رسائل التواصل (تُضاف فقط عند `includeContact=true`). |
| `sync_now` | — | مزامنة فورية من المنظومة ثم استخدام البيانات المحدّثة. |
| `navigate` | `screen`, `params?` | فتح شاشة في التطبيق. |

### شاشات `navigate` ومعاملاتها

`dashboard`, `timetable` (`day?`), `exams`, `courses` (`course?` اسم/رمز/مفتاح، `tab?` = `lectures` | `grades`), `transcript`, `plan`, `contact`, `result`, `settings`, `chat`.

يُحوّل `course` في `navigate` إلى مفتاح المقرر (مثل `101103`) واسمه الرسمي، ويُطبَّع `tab`، ويرفض أي شاشة/تبويب/مقرر غير معروف برسالة خطأ تعود للنموذج.

### البحث عن المقرر

`find_course` يقبل المفتاح أو الرمز أو الاسم، مع تطبيع عربي (إزالة التشكيل والتطويل، توحيد أ/إ/آ → ا، ى → ي، ة → ه، الأرقام العربية → لاتينية، تصغير اللاتيني)، ثم مطابقة جزئية. إن تطابق أكثر من مقرر تُرجع رسالة تطلب التحديد.

## حلقة الوكيل (`agent.rs`)

1. `AssistantService::run_turn` يتحقق من الإعدادات والمفتاح، ينشئ محادثة إن لزم (مع `ConversationCreated`)، يحفظ رسالة المستخدم ثم ينادي `execute_turn`.
2. تُبنى رسائل المزوّد: رسالة/رسالتا نظام + تاريخ المحادثة (آخر ~60,000 حرف، بحد أقصى 12,000 حرف لنتيجة أداة واحدة، مع إصلاح أي أداة بلا نتيجة).
3. كل جولة: استدعاء المزوّد مع بث `TextDelta` المدمج (~40ms/80 حرفاً).
   - إن طلب النموذج أدوات: تُحفظ رسالة المساعد مع `meta.toolCalls`، ثم لكل أداة `ToolCallStarted` → تنفيذ → `ToolCallFinished` → حفظ صف `tool` وإضافته للسياق.
   - بحد أقصى **6 جولات أدوات**، ثم تُستدعى الجولة الأخيرة بدون أدوات لإجبار النموذج على الإجابة.
   - عند نجاح أي طلب مع أدوات في وضع `auto` تُحفظ `supportsTools=true`.
4. الإجابة النهائية تُحفظ كرسالة مساعد وتُطلق `Done` مع `messageId` و`content` و`toolRounds` و`fallback`.

### التراجع التلقائي عند رفض الأدوات

في وضع `auto` فقط: إذا أعاد المزوّد خطأ 400/422 يبدو أنه يرفض الأدوات (`tool(s)`, `tool_choice`, `function`, `unsupported`…):

1. يُعاد بناء الرسائل بوضع السياق فقط: تعليمات نظام بديلة + رسالة نظام ثانية تحوي ملف بيانات الطالب المضغوط (JSON ≤ 28,000 حرف) + التاريخ بدون رسائل `tool` (تُتجاهل صفوف الأدوات والمساعد ذي الأدوات بلا نص).
2. يُعاد الطلب بدون `tools`. عند النجاح تُحفظ `supportsTools=false` فلا تتكرر المحاولة الفاشلة في الأيام التالية.
3. في وضع `on` لا يوجد تراجع؛ يصل الخطأ للمستخدم. في وضع `off` لا تُرسل الأدوات ابتداءً ويُحقن السياق المختصر دائماً.

### السياق المختصر

`context::build_compact_context` يجمع: overview (بدون لوحات الروابط وبدون هوية)، الجدول، الامتحانات (مع العدّ التنازلي)، المقررات (إحصاءات حضور + أعمال فصل كاملة + محاضرات)، كشف الدرجات، الخطة، والتواصل عند تفعيله.
إن تجاوز الحجم 28,000 حرف: تُقلَّص المحاضرات إلى آخر 8 لكل مقرر، ثم تُحذف قوائم المحاضرات (تبقى العدادات و`lecturesOmitted: true`).

## الخصوصية والإخفاء

- عند `redactPersonal=true` (الافتراضي) لا تُدرج المفاتيح `fullName`, `studentId`, `sequenceNumber`, `birthDate`, `phone`, `email`, `identity`, `photoDataUrl` في مخرجات الأدوات ولا في السياق المختصر.
- تُزال هذه المفاتيح أيضاً من نتائج الأدوات القديمة المخزّنة عند إعادة إرسال التاريخ للمزوّد (لو أُلغي الإخفاء لاحقاً).
- رسائل التواصل مستبعدة افتراضياً (`includeContact=false`).
- نص المستخدم يُرسل كما كتبه (قرار المستخدم)؛ التعليمات الإضافية تُرسل كما هي.

## أحداث البث (`AiEvent`)

| `type` | الحقول | متى |
| --- | --- | --- |
| `conversationCreated` | `conversationId`, `title` | عند إنشاء محادثة جديدة. |
| `textDelta` | `delta` | فروق نص المساعد. |
| `toolCallStarted` | `id`, `name`, `label` | بدء أداة. |
| `toolCallFinished` | `id`, `name`, `ok`, `summary` | انتهاء أداة. |
| `done` | `conversationId`, `messageId`, `content`, `fallback`, `toolRounds` | نهاية ناجحة (نهائي). |
| `cancelled` | `conversationId`, `messageId?`, `partial` | إلغاء المستخدم (نهائي)؛ يُحفظ النص الجزئي إن وُجد. |
| `error` | `code`, `message` | فشل (نهائي). |

رموز الأخطاء: `not_configured`, `invalid_config`, `unauthorized`, `model_not_found`, `rate_limited`, `network`, `bad_request`, `http`, `cancelled`, `protocol`, `storage`, `other`.

> ملاحظة للواجهة (م3): عند استلام `ToolCallStarted` تظهر بطاقة الأداة بحالة تحميل؛ إذا كان هناك نص متدفق سابق (مقدمة النموذج) يُثبَّت كفقاعة مساعد ثم تبدأ فقاعة جديدة للإجابة النهائية. عند `error` تُزال فقاعة البث. عند `cancelled` يُثبَّت النص الجزئي.

## واجهة `AssistantService`

- `settings()`, `save_settings(&AiSettings)` (تنظيف وتطبيع)، `presets()`.
- `api_key(provider_id)` (للاستخدام الداخلي فقط)، `has_api_key`, `save_api_key`, `delete_api_key`.
- `client(...)`, `test_connection(&settings, key_override?)` (يخزّن قائمة الموديلات ويختار أول موديل إن كان الحقل فارغاً)، `list_models(...)`, `validate_base_url(raw)`.
- `list_conversations(account_id)`, `create_conversation`, `rename_conversation`, `delete_conversation(account_id, id)`, `messages(id)`.
- `run_turn(RunRequest { account_id, conversation_id?, text, backend, tx, cancel })`.

## تجربة المزوّد الحقيقي (Token Harbor)

المطلوب من المستخدم: **Base URL** و**اسم الموديل** (من لوحة Token Harbor) ومفتاح API.
حتى تتوفر هذه القيم، كل اختبارات المزوّد تجري على خوادم wiremock محلية (بث SSE، JSON عادي، أخطاء 400/401/404/429، انقسام UTF-8 عبر الحزم، الإلغاء).

```powershell
cit-cli ai-config --ai-base-url https://<token-harbor-host>/v1 --ai-model <model> --ai-api-key <key>
cit-cli ask "لخص وضعي الدراسي"
```
