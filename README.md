# تطبيق الطالب — كلية التقنية الصناعية مصراتة

تطبيق سطح مكتب خفيف وسريع لنظام الطالب في كلية التقنية الصناعية – مصراتة
(<https://erp.cit.edu.ly/resultab/index.php>) مع مساعد ذكاء اصطناعي مدمج.

- تسجيل دخول تلقائي ببيانات محفوظة (رقم القيد + كلمة المرور) وجلب كل بيانات الطالب في الخلفية.
- عرض فوري من الذاكرة المحلية عند فتح التطبيق، والتحديث في الخلفية، والعمل دون إنترنت بآخر نسخة محفوظة.
- مساعد ذكي يتصل بأي مزوّد متوافق مع OpenAI (منهج Token Harbor) بمفتاح المستخدم الخاص،
  يقرأ بيانات الطالب عبر أدوات آمنة (بدون صلاحيات كتابة) ويستطيع فتح شاشات التطبيق.
- واجهة عربية RTL عصرية (فاتح/داكن) بهوية برتقالية/رمادية وخط Tajawal محلي.

## حالة المشروع

| المرحلة | المحتوى | الحالة |
| --- | --- | --- |
| م0/م1 | `cit-core`: عميل المنظومة، المحلّلات، التخزين، المزامنة، الأسرار + `cit-cli` | مكتملة ومختبرة |
| م2 | `cit-ai`: مزوّد OpenAI-compatible، بث SSE، الأدوات، حلقة الوكيل، السياق والخصوصية، تخزين المحادثات | مكتملة ومختبرة |
| م3 | `src-tauri` (Tauri 2) + واجهة Svelte 5 + المساعد | التالية |
| م4–م6 | تقوية أمنية، حزمة NSIS، تحسينات إضافية | لاحقاً |

## بنية المستودع

```
crates/
  cit-core/   كل ما يتعلق بمنظومة الكلية: HTTP، الجلسة، تحليل HTML، SQLite، المزامنة، الأسرار
  cit-ai/     المساعد: المزوّد، الأدوات، حلقة الوكيل، السياق المخفى الهوية، المحادثات
  cit-cli/    أداة سطر أوامر للمطور (فحص cit-core و cit-ai دون واجهة)
tests/
  fixtures/   صفحات HTML حقيقية مجهّلة + صفحات حالات حدّية (تُستخدم في الاختبارات)
docs/         معمارية، خريطة الموقع، تصميم المساعد
ui/           (م3) واجهة Svelte + خطوط Tajawal محلية
src-tauri/    (م3) غلاف Tauri وأوامر Rust للواجهة
```

## البناء والاختبار

المتطلبات: Rust (stable) على Windows. لا حاجة لأي أدوات نظام إضافية للبناء الحالي.

```powershell
cargo test --workspace          # كل الاختبارات (fixtures حقيقية + خوادم وهمية)
cargo clippy --workspace --all-targets
cargo build -p cit-cli          # أداة CLI
```

> ملاحظة: في PowerShell قد تظهر رسالة `Exit code: 1` بعد أوامر cargo الناجحة لأن cargo يكتب
> تقدّمه على stderr؛ الحكم يكون من مخرجات الاختبار (`test result: ok`).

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

تفاصيل أكثر: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)، [docs/AI.md](docs/AI.md)، [docs/SITE-MAP.md](docs/SITE-MAP.md).
