# تطبيق الطالب — كلية التقنية الصناعية مصراتة

تطبيق سطح مكتب خفيف وسريع لنظام الطالب في كلية التقنية الصناعية – مصراتة
(<https://erp.cit.edu.ly/resultab/index.php>) مع مساعد ذكاء اصطناعي مدمج.

- تسجيل دخول تلقائي ببيانات محفوظة (رقم القيد + كلمة المرور) وجلب كل بيانات الطالب في الخلفية،
  مع إمكانية الدخول بضغطة واحدة على أي حساب محفوظ من شاشة البداية.
- عرض فوري من الذاكرة المحلية عند فتح التطبيق، والتحديث في الخلفية، والعمل دون إنترنت بآخر نسخة محفوظة.
- مساعد ذكي يتصل بأي مزوّد متوافق مع OpenAI (Token Harbor، OpenAI، Gemini، OpenRouter، Groq، DeepSeek،
  Mistral، xAI، Together، Ollama، LM Studio… مع خيار «مزوّد آخر») بمفتاح المستخدم الخاص،
  يقرأ بيانات الطالب عبر أدوات آمنة (بدون صلاحيات كتابة) ويستطيع فتح شاشات التطبيق.
- المساعد في **نافذة عائمة صغيرة أسفل يسار الشاشة** (زر «المساعد»)، ويمكن تكبيره لشاشة كاملة.
- واجهة عربية RTL عصرية (فاتح/داكن) بهوية برتقالية/رمادية وخط Tajawal محلي، مع إمكانية إظهار/إخفاء
  الصورة الشخصية (يُحفظ الاختيار للجهاز).
- جدول المحاضرات: الأيام في العمود الأيمن والأوقات في الصف العلوي.

## حالة المشروع

| المرحلة | المحتوى | الحالة |
| --- | --- | --- |
| م0/م1 | `cit-core`: عميل المنظومة، المحلّلات، التخزين، المزامنة، الأسرار + `cit-cli` | مكتملة ومختبرة |
| م2 | `cit-ai`: مزوّد OpenAI-compatible، بث SSE، الأدوات، حلقة الوكيل، السياق والخصوصية، تخزين المحادثات | مكتملة ومختبرة |
| م3 | `src-tauri` (Tauri 2) + واجهة Svelte 5 + المساعد | مكتملة — مختبرة على المنظومة الحية وعلى Token Harbor الحقيقي |
| م4 | تقوية أمنية (حدود الاستجابات، تحقق المدخلات، تصفير الأسرار، CSP/Prototype) | مكتملة — [docs/SECURITY.md](docs/SECURITY.md) |
| م5 | حزمة NSIS وتوقيع/نشر | لاحقاً (لم تبدأ) |
| م6 | تحسينات إضافية | لاحقاً |

## بنية المستودع

```
crates/
  cit-core/   كل ما يتعلق بمنظومة الكلية: HTTP، الجلسة، تحليل HTML، SQLite، المزامنة، الأسرار
  cit-ai/     المساعد: المزوّد، الأدوات، حلقة الوكيل، السياق المخفى الهوية، المحادثات
  cit-cli/    أداة سطر أوامر للمطور (فحص cit-core و cit-ai دون واجهة)
tests/
  fixtures/   صفحات HTML حقيقية مجهّلة + صفحات حالات حدّية (تُستخدم في الاختبارات)
docs/         معمارية، خريطة الموقع، تصميم المساعد
ui/           واجهة Svelte 5 + TypeScript + خطوط Tajawal محلية (Vite)
src-tauri/    غلاف Tauri 2: أوامر Rust رقيقة + أحداث بث + أيقونات التطبيق
```

## البناء والاختبار

المتطلبات: Rust (stable) على Windows. لتطبيق سطح المكتب أيضاً: Node.js 20+ وnpm (وWebView2
متوفر افتراضياً في Windows 10/11).

```powershell
cargo test --workspace          # كل الاختبارات (fixtures حقيقية + خوادم وهمية)
cargo clippy --workspace --all-targets
cargo build -p cit-cli          # أداة CLI
```

> ملاحظة: في PowerShell قد تظهر رسالة `Exit code: 1` بعد أوامر cargo الناجحة لأن cargo يكتب
> تقدّمه على stderr؛ الحكم يكون من مخرجات الاختبار (`test result: ok`).

### تطبيق سطح المكتب (Tauri 2 + Svelte 5)

```powershell
cd ui
npm install
npm run check          # فحص Svelte/TypeScript
npm run build          # يبني الواجهة إلى ui/dist

# تشغيل للتطوير: نافذة Vite على 1420 ثم نافذة Tauri
npm run dev            # نافذة أولى (اتركها مفتوحة)
npm run tauri -- dev   # نافذة ثانية

# بناء التطبيق مع الواجهة المضمّنة (بدون مثبّت)
npm run tauri -- build --debug --no-bundle

# حزمة الإصدار الكاملة (مثبّت NSIS في target/release/bundle/nsis)
npm run tauri -- build
```

- `npm run tauri` ينتقل تلقائياً إلى جذر المستودع لأن `src-tauri/` موجود هناك، وينفّذ
  `beforeDevCommand`/`beforeBuildCommand` من `src-tauri` (لذلك `npm --prefix ../ui ...`).
- `cargo build -p cit-student-app` (بدون Tauri CLI) ينتج نسخة تطوير تعتمد على `devUrl`
  (http://localhost:1420)، بينما `npm run tauri -- build` يضمّن `ui/dist` داخل الملف التنفيذي.
- إذا لم يجد Tauri CLI أداة `cargo` رغم تثبيتها، فغالباً يوجد اقتباس شاذ (`"`) داخل `PATH`؛
  أزل الاقتباسات قبل التشغيل: `$env:PATH = $env:PATH -replace '"',''`.

#### معاينة الواجهة بدون تشغيل نافذة (للتطوير فقط)

بعد تشغيل `npm run dev` يمكن فتح `http://localhost:1420/?mock=1&screen=timetable&theme=light` في أي متصفح
(أو Edge بلا واجهة `--headless=new --screenshot=...`) لمعاينة أي شاشة ببيانات وهمية مجهّلة دون لمس بياناتك:
`screen` = `dashboard|timetable|exams|courses|transcript|plan|contact|result|settings|chat`،
و`theme=light|dark`، و`photo=0` لإخفاء الصورة، و`chat=1` لفتح النافذة العائمة، و`conv=conv_mock_1` لتحميل محادثة،
و`login=1` لشاشة الدخول. الكود في `ui/src/lib/mock.ts` ويعمل فقط في وضع التطوير (يُستبعد من بناء الإنتاج).

### الاستخدام

1. أول تشغيل: سجّل الدخول برقم القيد وكلمة المرور (تُحفظ في Windows Credential Manager). في المرات التالية
   يفتح التطبيق مباشرة على بياناتك؛ ويمكن أيضاً الضغط على أي حساب محفوظ في شاشة البداية للدخول به فوراً.
2. لتفعيل المساعد: الإعدادات ← المساعد الذكي ← اختر المزوّد من القائمة (21 مزوّداً جاهزاً + «مزوّد آخر»،
   منها Token Harbor المضبوط افتراضياً على `https://tokenharbor.ai/v1` وموديل `deepseek-v4.1-flash:free`) ← أدخل مفتاح API
   واضغط «اختبار الاتصال» (يُحفظ المفتاح تلقائياً عند النجاح). عند اختيار «مزوّد آخر» يظهر حقل Base URL فقط.
   قائمة الموديلات تعرض **الأسماء المعروضة** (مثل «DeepSeek V4.1 Flash (مجاني)») بدل المعرّفات البرمجية.
3. زر «المساعد» العائم أسفل يسار الشاشة يفتح نافذة محادثة صغيرة من أي شاشة؛ وزر التكبير يفتحها بملء الشاشة.
4. الإعدادات ← المظهر: تبديل فاتح/داكن، وإظهار/إخفاء الصورة الشخصية (يُحفظ الاختيار للجهاز).

## تجربة سطر الأوامر

```powershell
# تسجيل الدخول والجلب الكامل (يُخزَّن في %LOCALAPPDATA%\cit-student-app\cit.db ومخزن أسرار Windows)
$env:CIT_PASSWORD = "******"
.\target\debug\cit-cli.exe login --student-id <رقم القيد>
.\target\debug\cit-cli.exe status
.\target\debug\cit-cli.exe dump --section timetable --pretty
.\target\debug\cit-cli.exe sync
.\target\debug\cit-cli.exe logout

# إعداد المساعد مرة واحدة ثم السؤال
.\target\debug\cit-cli.exe ai-config --ai-base-url https://<host>/v1 --ai-model <model> --ai-api-key <key>
.\target\debug\cit-cli.exe ask "متى أقرب امتحان؟"
.\target\debug\cit-cli.exe ask "كم نسبة غيابي في رياضة 1؟" --conversation <id>
```

للتجارب على خادم وهمي: أضف `--memory-secrets --base-url http://127.0.0.1:<port>` قبل الأمر.

## الأمان (ملخص)

- كلمة مرور المنظومة، كوكي الجلسة، ومفتاح API للمساعد تُحفظ حصراً في **Windows Credential Manager**
  ولا تُكتب في SQLite ولا السجلات ولا تُرسل للواجهة.
- كل الاتصالات HTTPS؛ المنظومة محصورة في `erp.cit.edu.ly`، ولا تُتبَّع التحويلات تلقائياً.
- مفتاح API يُرسل فقط لمزوّد الذكاء الاصطناعي الذي يحدده المستخدم، ولا يُتبَع عبر أي تحويل.
- إخفاء الهوية (الاسم، رقم القيد، الهاتف، البريد، تاريخ الميلاد) **مفعّل افتراضياً** في كل ما يُرسل للمزوّد.
- رسائل التواصل مع التسجيل غير مشمولة افتراضياً.
- الأدوات كلها **قراءة فقط** إضافة إلى `sync_now` و `navigate`؛ لا توجد أي أداة كتابة في الإصدار 1.0.
- **حدود صارمة** على أحجام الاستجابات (صفحات المنظومة 4MB، الصورة 5MB، استجابة المزوّد 8MB، سطر SSE 1MB،
  إجمالي البث 32MB) وعلى المدخلات (الرسالة 8000 حرف، العنوان 120، مفتاح API سطر واحد ≤ 4096 بايت…).
- التحقق من عناوين الخدمة (HTTPS فقط، بلا `user:pass@` أو استعلام)، وتصفير المفاتيح من الذاكرة، وCSP صارم.

تفاصيل أكثر: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)، [docs/AI.md](docs/AI.md)، [docs/SITE-MAP.md](docs/SITE-MAP.md)،
[docs/SECURITY.md](docs/SECURITY.md).
