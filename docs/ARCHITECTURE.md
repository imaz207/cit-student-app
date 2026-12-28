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
| `settings.rs` | `AiSettings` (تُخزَّن في جدول `settings` تحت `ai.settings`) و`ToolMode` وثلاثة إعدادات مزوّد جاهزة: `token-harbor`, `openai-compatible`, `openai`. |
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

## تدفق فتح التطبيق (م3)

1. قراءة `startup_state()` من SQLite (بدون شبكة) وعرض البيانات المحفوظة فوراً.
2. في الخلفية `sync_last()` مع بث `SyncEvent` للواجهة لتحديث الأقسام شيئاً فشيئاً.
3. عند الفشل (دون إنترنت) تبقى البيانات المعروضة مع مؤشر "آخر مزامنة" وحالة كل قسم.

## قرارات تصميمية

- **HTTP مباشر + تحليل HTML** بدل webview مضمّن: أخفّ، أسرع، آمن، ويعمل دون فتح نافذة متصفح.
- **Rust للأدوات والحسابات**: النموذج لا يحسب تواريخ/نسب بنفسه؛ يستلم حقائق جاهزة.
- **لا أدوات كتابة**: تقليل المخاطر إلى الحد الأدنى في 1.0.
- **معرّفات الأقسام والأخطاء ثابتة إنجليزية** (`dashboard`, `network`, ...) والرسائل عربية للعرض.
