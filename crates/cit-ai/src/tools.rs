//! Tool engine: everything the assistant is allowed to query or do.
//!
//! All computation (days until exams, absence percentages, totals, course
//! name resolution) happens here in Rust; the model only receives ready
//! structured facts. Personal data is redacted here by default.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{Local, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use cit_core::models::*;
use cit_core::service::CachedData;
use cit_core::study::{
    evaluate_absence, gpa_overview, gpa_simulate, today_briefing, GpaSelection, StudySettings,
};
use cit_core::sync::{SectionOutcome, SyncReport};

// ------------------------------------------------------------------ backend

/// Outcome of a sync triggered from the chat, in a UI-friendly shape.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncToolOutcome {
    pub ok: bool,
    pub message: String,
    pub fresh_sections: Vec<String>,
    pub failed_sections: Vec<String>,
    pub blocked_sections: Vec<String>,
    pub error: Option<String>,
}

impl SyncToolOutcome {
    /// Summarise a portal sync report for the `sync_now` tool and tool cards.
    pub fn from_report(report: &SyncReport) -> Self {
        let mut fresh = Vec::new();
        let mut failed = Vec::new();
        let mut blocked = Vec::new();
        for r in &report.results {
            match &r.outcome {
                SectionOutcome::Fresh { .. } => fresh.push(r.section.clone()),
                SectionOutcome::Failed { .. } => failed.push(r.section.clone()),
                SectionOutcome::Blocked { .. } | SectionOutcome::Unavailable { .. } => {
                    blocked.push(r.section.clone())
                }
            }
        }
        let ok = report.error.is_none() && failed.is_empty();
        let message = match (&report.error, failed.is_empty()) {
            (Some(err), _) => format!("تعذر تحديث البيانات: {}", err.message),
            (None, false) => format!("تم التحديث جزئياً: فشل {} قسم.", failed.len()),
            (None, true) => format!("تم تحديث البيانات ({} قسم).", fresh.len()),
        };
        SyncToolOutcome {
            ok,
            message,
            fresh_sections: fresh,
            failed_sections: failed,
            blocked_sections: blocked,
            error: report.error.as_ref().map(|e| e.code.clone()),
        }
    }

    /// Failure that happened before any sync could run (no account, storage error).
    pub fn failure(message: impl Into<String>, code: impl Into<String>) -> Self {
        SyncToolOutcome {
            ok: false,
            message: message.into(),
            error: Some(code.into()),
            ..Default::default()
        }
    }
}

/// Bridge between the AI layer and the app (portal cache, sync, navigation).
///
/// Implemented by the Tauri app state and by the CLI; tests use a mock.
#[async_trait]
pub trait ToolBackend: Send + Sync {
    /// Cached data of the active account.
    async fn cached_data(&self) -> Result<CachedData, String>;
    /// Run a sync now and summarise the result.
    async fn sync_now(&self) -> SyncToolOutcome;
    /// Ask the UI to open a screen with optional params.
    fn navigate(&self, screen: &str, params: Value) -> Result<(), String>;
    /// Short description of the screen the user is currently viewing.
    fn screen_context(&self) -> Option<String> {
        None
    }
    /// The user's study settings (absence threshold). Defaults are used when
    /// no settings were saved.
    fn study_settings(&self) -> StudySettings {
        StudySettings::default()
    }
    /// Locally cached college announcements (public data, no account needed).
    async fn announcements(&self) -> Result<Vec<Announcement>, String> {
        Err("إعلانات الكلية غير متاحة في هذه البيئة.".to_string())
    }
}

// -------------------------------------------------------------- tool engine

/// Screens the assistant may navigate to.
pub const ALLOWED_SCREENS: [&str; 11] = [
    "dashboard",
    "timetable",
    "exams",
    "courses",
    "transcript",
    "plan",
    "contact",
    "result",
    "announcements",
    "settings",
    "chat",
];

pub fn screen_label(screen: &str) -> &'static str {
    match screen {
        "dashboard" => "الرئيسية",
        "timetable" => "جدول المحاضرات",
        "exams" => "جدول الامتحانات النهائية",
        "courses" => "مقررات الفصل",
        "transcript" => "كشف الدرجات",
        "plan" => "المقررات المطلوبة",
        "contact" => "التواصل",
        "result" => "نتيجة الفصل",
        "announcements" => "الإعلانات",
        "settings" => "الإعدادات",
        "chat" => "المساعد الذكي",
        _ => "شاشة غير معروفة",
    }
}

/// Arabic label for a tool (used in UI tool cards).
pub fn tool_label(name: &str) -> &'static str {
    match name {
        "get_overview" => "نظرة عامة",
        "get_timetable" => "جدول المحاضرات",
        "get_exams" => "جدول الامتحانات",
        "list_courses" => "قائمة المقررات",
        "get_attendance" => "الحضور والغياب",
        "get_lectures" => "المحاضرات",
        "get_coursework" => "أعمال الفصل",
        "get_transcript" => "كشف الدرجات",
        "get_plan" => "الخطة الدراسية",
        "get_today_briefing" => "ملخص اليوم",
        "evaluate_absence" => "تقييم الحرمان",
        "get_announcements" => "إعلانات الكلية",
        "simulate_gpa" => "حساب المعدل المتوقع",
        "get_contact_messages" => "رسائل التواصل",
        "sync_now" => "تحديث البيانات من المنظومة",
        "navigate" => "فتح شاشة",
        _ => "أداة",
    }
}

/// Result of executing one tool.
#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub ok: bool,
    /// Short Arabic description shown in the UI tool card.
    pub summary: String,
    /// Payload sent back to the model (and stored in the tool message row).
    pub data: Value,
}

impl ToolOutput {
    pub fn ok(summary: impl Into<String>, data: Value) -> Self {
        Self {
            ok: true,
            summary: summary.into(),
            data,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            ok: false,
            summary: message.clone(),
            data: json!({"ok": false, "error": message}),
        }
    }
}

pub struct ToolEngine {
    backend: Arc<dyn ToolBackend>,
    redact: bool,
    include_contact: bool,
    today: NaiveDate,
}

impl ToolEngine {
    pub fn new(
        backend: Arc<dyn ToolBackend>,
        redact: bool,
        include_contact: bool,
        today: NaiveDate,
    ) -> Self {
        Self {
            backend,
            redact,
            include_contact,
            today,
        }
    }

    /// OpenAI `tools` array for the current settings.
    pub fn definitions(&self) -> Vec<Value> {
        let mut defs = vec![
            tool_def(
                "get_overview",
                "ملخص شامل وسريع لحالة الطالب: الفصل الحالي، المعدلات والمؤشرات، عدد المقررات والوحدات، ملخص الامتحانات القادمة، ملخص كشف الدرجات والخطة الدراسية، وحالة تحديث البيانات.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "get_timetable",
                "جدول المحاضرات الأسبوعي: أوقات كل محاضرة، المقرر، النوع (نظري/عملي)، المجموعة أو القاعة. يمكن تمرير يوم معين مثل «السبت» أو «الأحد».",
                json!({
                    "type": "object",
                    "properties": {
                        "day": {"type": "string", "description": "اسم اليوم بالعربية (السبت، الأحد، الإثنين، الثلاثاء، الأربعاء، الخميس). اتركه فارغاً للجدول كاملاً."}
                    }
                }),
            ),
            tool_def(
                "get_exams",
                "مواعيد الامتحانات النهائية مرتبة حسب التاريخ مع حساب الأيام المتبقية لكل امتحان (محسوبة في الخادم) وأقرب امتحان.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "list_courses",
                "قائمة مقررات الفصل الحالي مع الوحدات والمجموعات وملخص الحضور والغياب وملخص أعمال الفصل لكل مقرر.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "get_attendance",
                "تفاصيل الحضور والغياب ونسب الغياب المعتمدة وساعات الحضور والغياب لكل مقرر، أو لمقرر واحد عند تمرير اسمه.",
                json!({
                    "type": "object",
                    "properties": {
                        "course": {"type": "string", "description": "اسم المقرر أو رمزه (مثل «رياضة 1» أو «ع26102»). اتركه فارغاً لجميع المقررات."}
                    }
                }),
            ),
            tool_def(
                "get_lectures",
                "محاضرات مقرر معين مع تاريخها ونوعها وحالة الحضور فيها. يمكن تصفيتها: الكل، المحاضرات التي حضرها الطالب، التي غاب عنها، أو القادمة.",
                json!({
                    "type": "object",
                    "properties": {
                        "course": {"type": "string", "description": "اسم المقرر أو رمزه."},
                        "filter": {"type": "string", "enum": ["all", "present", "absent", "upcoming"], "description": "all=الكل (افتراضي)، present=الحاضر، absent=الغائب، upcoming=القادم."}
                    },
                    "required": ["course"]
                }),
            ),
            tool_def(
                "get_coursework",
                "أعمال الفصل (الدرجات القصيرة): البنود بدرجاتها القصوى والمرصودة والمجموع والنسبة المئوية، لمقرر واحد أو لجميع المقررات.",
                json!({
                    "type": "object",
                    "properties": {
                        "course": {"type": "string", "description": "اسم المقرر أو رمزه. اتركه فارغاً لجميع المقررات."}
                    }
                }),
            ),
            tool_def(
                "get_transcript",
                "كشف الدرجات: الملخص التراكمي (المعدل التراكمي، الوحدات والمقررات المنجزة والمسجلة) والفصول السابقة بمقرراتها ودرجاتها ونقاطها وملاحظات كل فصل.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "get_plan",
                "الخطة الدراسية (المقررات المطلوبة): نسبة الإنجاز، المقررات المتبقية، وقائمة المقررات مع حالة الإنجاز والإتاحة وروابط التنزيل إن وجدت.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "get_today_briefing",
                "ملخص اليوم للطالب: اليوم الحالي، أقرب محاضرة (جارية أو قادمة) مع وقتها ومكانها، أقرب امتحان قادم وكم يوماً بقي له، وأكثر مقرر يحتاج انتباهاً في الغياب. محسوب بالكامل في الخادم بتوقيت الجهاز.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "evaluate_absence",
                "تقييم الحرمان لكل مقرر بناءً على نسبة الغياب المسجلة في المنظومة وحد الحرمان الذي اختاره الطالب في الإعدادات (افتراضياً 25%). الحرمان يكون فقط عندما تتجاوز النسبة الحد بشكل صارم (المساواة ليست حرماناً)، ولكل من النظري والعملي على حدة. يعيد حالة كل مقرر (محروم/قريب/آمن/غير معروف) والساعات المتبقية.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "get_announcements",
                "أحدث إعلانات الكلية الرسمية من موقع الكلية (العنوان، التصنيف، التاريخ، المقتطف، والنص الكامل إن كان محفوظاً). استخدمها للإجابة عن أسئلة مثل «آخر إعلانات الكلية» أو «هل يوجد إعلان عن الامتحانات».",
                json!({
                    "type": "object",
                    "properties": {
                        "limit": {"type": "integer", "minimum": 1, "maximum": 10, "description": "عدد الإعلانات المطلوب (1 إلى 10، الافتراضي 5)."}
                    }
                }),
            ),
            tool_def(
                "simulate_gpa",
                "حساب المعدل الفصلي والتراكمي المتوقع (تقديري وليس رسمياً) بناءً على درجات افتراضية لمقررات الفصل الحالي. مرّر قائمة grades لكل مقرر تريد تقديره. قيم التقدير الرقمية تكون بنفس مقياس كشف الدرجات (تظهر في gradeScale ضمن نتيجة الأداة).",
                json!({
                    "type": "object",
                    "properties": {
                        "grades": {
                            "type": "array",
                            "description": "قائمة المقررات مع التقدير المتوقع لكل منها.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "course": {"type": "string", "description": "اسم المقرر أو رمزه."},
                                    "grade": {"type": "number", "description": "قيمة التقدير المتوقعة (مثل 4.0 أو 3.5)."}
                                },
                                "required": ["course", "grade"]
                            }
                        }
                    },
                    "required": ["grades"]
                }),
            ),
            tool_def(
                "sync_now",
                "تحديث بيانات الطالب الآن من منظومة الكلية عبر الإنترنت، مع تحديث إعلانات الكلية. استخدمها إذا طلب المستخدم التحديث أو إذا كانت البيانات المحفوظة ناقصة/قديمة.",
                json!({"type": "object", "properties": {}}),
            ),
            tool_def(
                "navigate",
                "فتح شاشة داخل التطبيق للمستخدم. استخدمها عندما يطلب المستخدم الانتقال أو العرض أو فتح صفحة معينة.",
                json!({
                    "type": "object",
                    "properties": {
                        "screen": {
                            "type": "string",
                            "enum": ALLOWED_SCREENS,
                            "description": "الشاشة المطلوبة: dashboard الرئيسية، timetable الجدول، exams الامتحانات، courses المقررات، transcript كشف الدرجات، plan الخطة، contact التواصل، result النتيجة، announcements الإعلانات، settings الإعدادات."
                        },
                        "params": {
                            "type": "object",
                            "description": "اختياري. لشاشة courses: {\"course\": \"اسم/رمز المقرر\", \"tab\": \"lectures\" أو \"grades\"}. لشاشة timetable: {\"day\": \"السبت\"}.",
                            "properties": {
                                "course": {"type": "string"},
                                "tab": {"type": "string"},
                                "day": {"type": "string"}
                            }
                        }
                    },
                    "required": ["screen"]
                }),
            ),
        ];
        if self.include_contact {
            defs.push(tool_def(
                "get_contact_messages",
                "رسائل التواصل بين الطالب وإدارة التسجيل (نص الرسالة، المرسل: student أو admin، الوقت).",
                json!({"type": "object", "properties": {}}),
            ));
        }
        defs
    }

    pub async fn execute(&self, name: &str, args: &Value) -> ToolOutput {
        match self.execute_inner(name, args).await {
            Ok((summary, data)) => ToolOutput::ok(summary, data),
            Err(message) => ToolOutput::error(message),
        }
    }

    async fn require_data(&self) -> Result<CachedData, String> {
        let data = self
            .backend
            .cached_data()
            .await
            .map_err(|e| format!("تعذر قراءة البيانات المحفوظة: {e}"))?;
        if data.account.is_none() && data.snapshots.is_empty() {
            return Err(
                "لا توجد بيانات محفوظة بعد. سجّل الدخول أولاً أو استخدم أداة sync_now لتحديث البيانات."
                    .to_string(),
            );
        }
        Ok(data)
    }

    async fn execute_inner(&self, name: &str, args: &Value) -> Result<(String, Value), String> {
        let args = if args.is_object() {
            args.clone()
        } else {
            json!({})
        };
        match name {
            "get_overview" => {
                let data = self.require_data().await?;
                let mut value = shape_overview(&data, self.today, self.redact, self.include_contact);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                }
                let courses = data.courses.as_ref().map(|c| c.courses.len()).unwrap_or(0);
                let exams = data.exams.as_ref().map(|e| e.exams.len()).unwrap_or(0);
                Ok((
                    format!("نظرة عامة: {courses} مقررات، {exams} مواعيد امتحانات"),
                    value,
                ))
            }
            "get_timetable" => {
                let data = self.require_data().await?;
                let timetable = data
                    .timetable
                    .as_ref()
                    .ok_or("جدول المحاضرات غير متوفر محلياً. استخدم sync_now لتحديث البيانات.")?;
                let day = arg_str(&args, "day");
                let day_filter = day
                    .as_deref()
                    .filter(|d| !matches!(d.to_ascii_lowercase().as_str(), "all" | "الكل" | "كل" | "الأسبوع" | "اسبوع"));
                let mut value = shape_timetable(timetable, day_filter)?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                    obj.insert("freshness".into(), freshness(&data, Section::Timetable));
                }
                let total = value.get("totalSessions").and_then(Value::as_u64).unwrap_or(0);
                let summary = match day_filter {
                    Some(d) => format!("جدول يوم {d}: {total} محاضرة"),
                    None => format!("الجدول الأسبوعي: {total} محاضرة"),
                };
                Ok((summary, value))
            }
            "get_exams" => {
                let data = self.require_data().await?;
                let exams = data
                    .exams
                    .as_ref()
                    .ok_or("بيانات الامتحانات غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let mut value = shape_exams(exams, self.today);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Exams));
                }
                let summary = if exams.unpublished {
                    "مواعيد الامتحانات لم تُنشر بعد".to_string()
                } else if exams.exams.is_empty() {
                    "لا توجد مواعيد امتحانات".to_string()
                } else {
                    format!("جدول الامتحانات: {} مواعيد", exams.exams.len())
                };
                Ok((summary, value))
            }
            "list_courses" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let mut value = shape_courses(page);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Courses));
                }
                let units: u32 = page.courses.iter().filter_map(|c| c.units).sum();
                Ok((
                    format!("المقررات: {} مقررات، {units} وحدة", page.courses.len()),
                    value,
                ))
            }
            "get_attendance" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات والحضور غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let query = arg_str(&args, "course");
                let mut value = shape_attendance(page, query.as_deref())?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Courses));
                }
                let summary = match query {
                    Some(q) => format!("حضور مقرر {q}"),
                    None => format!("ملخص الحضور لـ {} مقررات", page.courses.len()),
                };
                Ok((summary, value))
            }
            "get_lectures" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let course = arg_str(&args, "course").ok_or("يرجى تحديد اسم المقرر أو رمزه.")?;
                let filter = arg_str(&args, "filter").unwrap_or_else(|| "all".to_string());
                let mut value = shape_lectures(page, &course, &filter, self.today)?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Courses));
                }
                let count = value
                    .get("count")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let summary = format!("{count} محاضرة لمقرر {course}");
                Ok((summary, value))
            }
            "get_coursework" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let query = arg_str(&args, "course");
                let mut value = shape_coursework(page, query.as_deref())?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Courses));
                }
                let summary = match query {
                    Some(q) => format!("أعمال الفصل لمقرر {q}"),
                    None => format!("أعمال الفصل لـ {} مقررات", page.courses.len()),
                };
                Ok((summary, value))
            }
            "get_transcript" => {
                let data = self.require_data().await?;
                let transcript = data
                    .transcript
                    .as_ref()
                    .ok_or("كشف الدرجات غير متوفر محلياً. استخدم sync_now لتحديث البيانات.")?;
                let mut value = shape_transcript(transcript);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Transcript));
                }
                Ok((
                    format!("كشف الدرجات: {} فصول", transcript.terms.len()),
                    value,
                ))
            }
            "get_plan" => {
                let data = self.require_data().await?;
                let plan = data
                    .plan
                    .as_ref()
                    .ok_or("بيانات الخطة الدراسية غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let mut value = shape_plan(plan, self.redact);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Plan));
                }
                let summary = if plan.empty {
                    "الخطة الدراسية: لا توجد مقررات معروضة".to_string()
                } else {
                    format!(
                        "الخطة الدراسية: {} مقرر، الإنجاز {}%",
                        plan.items.len(),
                        plan.completion_percent
                            .map(|p| p.to_string())
                            .unwrap_or_else(|| "—".into())
                    )
                };
                Ok((summary, value))
            }
            "get_contact_messages" => {
                if !self.include_contact {
                    return Err("رسائل التواصل غير مفعّلة في إعدادات المساعد.".to_string());
                }
                let data = self.require_data().await?;
                let contact = data
                    .contact
                    .as_ref()
                    .ok_or("بيانات التواصل غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let mut value = shape_contact(contact);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("freshness".into(), freshness(&data, Section::Contact));
                }
                Ok((format!("رسائل التواصل: {}", contact.messages.len()), value))
            }
            "get_today_briefing" => {
                let data = self.require_data().await?;
                let threshold = self.backend.study_settings().absence_threshold;
                let report = data
                    .courses
                    .as_ref()
                    .map(|page| evaluate_absence(page, data.dashboard.as_ref(), threshold));
                let briefing = today_briefing(
                    Local::now().naive_local(),
                    data.timetable.as_ref(),
                    data.exams.as_ref(),
                    report.as_ref(),
                );
                let mut value =
                    serde_json::to_value(&briefing).map_err(|e| e.to_string())?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                }
                Ok((format!("ملخص يوم {}", briefing.weekday), value))
            }
            "evaluate_absence" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات والحضور غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let threshold = self.backend.study_settings().absence_threshold;
                let report = evaluate_absence(page, data.dashboard.as_ref(), threshold);
                let mut value =
                    serde_json::to_value(&report).map_err(|e| e.to_string())?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                }
                let summary = format!(
                    "تقييم الحرمان (الحد {}%): {} مقرر متجاوز، {} مقترب",
                    threshold, report.deprived_count, report.near_count
                );
                Ok((summary, value))
            }
            "get_announcements" => {
                let items = self.backend.announcements().await?;
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(5)
                    .clamp(1, 10) as usize;
                let total = items.len();
                let list: Vec<Value> = items
                    .into_iter()
                    .take(limit)
                    .map(|a| {
                        let body = a.body.unwrap_or_default();
                        let body: String = body.chars().take(2500).collect();
                        let date = if a.date_text.trim().is_empty() {
                            a.published_at
                        } else {
                            Some(a.date_text)
                        };
                        json!({
                            "id": a.id,
                            "category": a.category,
                            "title": a.title,
                            "date": date,
                            "excerpt": a.excerpt,
                            "body": if body.trim().is_empty() { Value::Null } else { json!(body) },
                            "url": a.url,
                        })
                    })
                    .collect();
                if total == 0 {
                    return Err(
                        "لم تُجلب إعلانات الكلية بعد. استخدم sync_now لتحديث البيانات ثم أعد المحاولة."
                            .to_string(),
                    );
                }
                let value = json!({"ok": true, "total": total, "announcements": list});
                Ok((format!("إعلانات الكلية: {total} إعلان متاح"), value))
            }
            "simulate_gpa" => {
                let data = self.require_data().await?;
                let page = data
                    .courses
                    .as_ref()
                    .ok_or("بيانات المقررات غير متوفرة محلياً. استخدم sync_now لتحديث البيانات.")?;
                let overview = gpa_overview(data.transcript.as_ref(), Some(page));
                let grades = args
                    .get("grades")
                    .and_then(Value::as_array)
                    .ok_or("يرجى تمرير grades كقائمة من العناصر {\"course\", \"grade\"}.")?;
                let mut selections = Vec::new();
                for item in grades {
                    let course_query = arg_str(item, "course")
                        .ok_or("يرجى تحديد اسم المقرر أو رمزه في grades.")?;
                    let course = find_course(&page.courses, &course_query)?;
                    let grade = item
                        .get("grade")
                        .and_then(Value::as_f64)
                        .ok_or("يرجى تمرير grade كرقم (مثل 4.0).")?;
                    selections.push(GpaSelection {
                        key: course.key.clone(),
                        grade_value: grade,
                    });
                }
                let sim = gpa_simulate(data.transcript.as_ref(), Some(page), &selections)
                    .map_err(|e| e.to_string())?;
                let mut value = serde_json::to_value(&sim).map_err(|e| e.to_string())?;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                    obj.insert("currentCumulativeGpa".into(), json!(overview.cumulative_gpa));
                    obj.insert(
                        "gradeScale".into(),
                        serde_json::to_value(&overview.grade_scale)
                            .unwrap_or_else(|_| json!([])),
                    );
                    obj.insert(
                        "note".into(),
                        json!("تقدير تقريبي مبني على درجات افتراضية وليس نتيجة رسمية."),
                    );
                }
                let summary = match sim.cumulative_gpa {
                    Some(v) => format!("المعدل التراكمي المتوقع: {v}"),
                    None => "لم يتم تحديد درجات للمحاكاة".to_string(),
                };
                Ok((summary, value))
            }
            "sync_now" => {
                let outcome = self.backend.sync_now().await;
                let data = serde_json::to_value(&outcome).unwrap_or_else(|_| json!({}));
                let summary = if outcome.message.trim().is_empty() {
                    if outcome.ok {
                        "تم تحديث البيانات".to_string()
                    } else {
                        "تعذر تحديث البيانات".to_string()
                    }
                } else {
                    outcome.message.clone()
                };
                Ok((summary, data))
            }
            "navigate" => {
                let screen = arg_str(&args, "screen").ok_or("يرجى تحديد الشاشة المطلوبة.")?;
                if !ALLOWED_SCREENS.contains(&screen.as_str()) {
                    return Err(format!(
                        "شاشة غير معروفة: {screen}. الشاشات المتاحة: {}",
                        ALLOWED_SCREENS.join(", ")
                    ));
                }
                let mut params = args
                    .get("params")
                    .filter(|v| v.is_object())
                    .cloned()
                    .unwrap_or_else(|| json!({}));

                if screen == "courses" {
                    if let Some(q) = arg_str(&params, "course") {
                        if let Ok(data) = self.backend.cached_data().await {
                            if let Some(page) = data.courses.as_ref() {
                                let c = find_course(&page.courses, &q)?;
                                params["course"] = json!(c.key);
                                params["courseName"] = json!(c.name);
                            }
                        }
                    }
                    if let Some(tab) = arg_str(&params, "tab") {
                        let canonical = match normalize_ar(&tab).as_str() {
                            "lectures" | "المحاضرات" | "محاضرات" | "المحاضره" => Some("lectures"),
                            "grades" | "اعمال الفصل" | "الدرجات" | "درجات" | "الدرجه" => {
                                Some("grades")
                            }
                            _ => None,
                        };
                        match canonical {
                            Some(t) => params["tab"] = json!(t),
                            None => {
                                return Err(format!(
                                    "قيمة تبويب غير معروفة: {tab}. القيم المتاحة: lectures أو grades."
                                ))
                            }
                        }
                    }
                }

                self.backend
                    .navigate(&screen, params.clone())
                    .map_err(|e| format!("تعذر فتح الشاشة: {e}"))?;
                let label = screen_label(&screen);
                Ok((
                    format!("فتح شاشة {label}"),
                    json!({
                        "ok": true,
                        "screen": screen,
                        "screenLabel": label,
                        "params": params,
                        "message": format!("تم فتح شاشة {label} في التطبيق."),
                    }),
                ))
            }
            other => Err(format!(
                "أداة غير معروفة: {other}. الأدوات المتاحة: get_overview, get_timetable, get_exams, list_courses, get_attendance, get_lectures, get_coursework, get_transcript, get_plan, get_today_briefing, evaluate_absence, get_announcements, simulate_gpa, sync_now, navigate."
            )),
        }
    }
}

fn tool_def(name: &str, description: &str, parameters: Value) -> Value {
    json!({
        "type": "function",
        "function": {"name": name, "description": description, "parameters": parameters}
    })
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

// ------------------------------------------------------------ date helpers

pub fn today_local() -> NaiveDate {
    Local::now().date_naive()
}

pub fn weekday_ar(day: Weekday) -> &'static str {
    match day {
        Weekday::Sat => "السبت",
        Weekday::Sun => "الأحد",
        Weekday::Mon => "الإثنين",
        Weekday::Tue => "الثلاثاء",
        Weekday::Wed => "الأربعاء",
        Weekday::Thu => "الخميس",
        Weekday::Fri => "الجمعة",
    }
}

/// Parse portal dates: `dd/mm/yyyy` (exams) or `yyyy-mm-dd` (lectures, ISO).
pub fn parse_portal_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() == 3 {
        let d: u32 = parts[0].parse().ok()?;
        let m: u32 = parts[1].parse().ok()?;
        let y: i32 = parts[2].parse().ok()?;
        return NaiveDate::from_ymd_opt(y, m, d);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn countdown_ar(days: i64) -> String {
    if days < 0 {
        format!("مضى منذ {} يوم", -days)
    } else if days == 0 {
        "اليوم".to_string()
    } else if days == 1 {
        "غداً".to_string()
    } else if days == 2 {
        "بعد يومين".to_string()
    } else if days <= 10 {
        format!("بعد {days} أيام")
    } else {
        format!("بعد {days} يوماً")
    }
}

fn fmt_ts(ts: Option<i64>) -> Option<String> {
    ts.and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
}

fn age_hours(ts: i64) -> f64 {
    let diff = cit_core::now_unix() - ts;
    round2(diff as f64 / 3600.0)
}

fn non_empty_or_null(s: &str) -> Value {
    let t = s.trim();
    if t.is_empty() {
        Value::Null
    } else {
        json!(t)
    }
}

// ---------------------------------------------------------- text utilities

/// Normalize Arabic text for tolerant matching: strips diacritics/tatweel,
/// unifies alef/ya/ta-marbuta variants, lowercases Latin, converts
/// Arabic-Indic digits and collapses whitespace.
pub fn normalize_ar(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{0640}'
            | '\u{200C}'..='\u{200F}'
            | '\u{FEFF}' => {}
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ى' => out.push('ي'),
            'ة' => out.push('ه'),
            'ؤ' => out.push('و'),
            'ئ' => out.push('ي'),
            '٠'..='٩' => {
                let d = (ch as u32 - '٠' as u32) as u8;
                out.push((b'0' + d) as char);
            }
            c if c.is_whitespace() => out.push(' '),
            c => {
                for lower in c.to_lowercase() {
                    out.push(lower);
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn course_names(courses: &[Course]) -> String {
    courses
        .iter()
        .map(|c| format!("{} ({})", c.name, c.code))
        .collect::<Vec<_>>()
        .join("، ")
}

/// Resolve a user/model supplied course name, code or key to a course.
pub fn find_course<'a>(courses: &'a [Course], query: &str) -> Result<&'a Course, String> {
    let raw = query.trim();
    if raw.is_empty() {
        return Err("يرجى تحديد المقرر (الاسم أو الرمز).".to_string());
    }
    if let Some(c) = courses
        .iter()
        .find(|c| c.key == raw || c.code == raw || c.name == raw)
    {
        return Ok(c);
    }
    let q = normalize_ar(raw);
    if q.is_empty() {
        return Err("اسم المقرر فارغ.".to_string());
    }
    if let Some(c) = courses.iter().find(|c| {
        normalize_ar(&c.key) == q || normalize_ar(&c.code) == q || normalize_ar(&c.name) == q
    }) {
        return Ok(c);
    }
    let matches: Vec<&Course> = courses
        .iter()
        .filter(|c| {
            let name = normalize_ar(&c.name);
            let code = normalize_ar(&c.code);
            name.contains(&q) || q.contains(&name) || code.contains(&q) || q.contains(&code)
        })
        .collect();
    match matches.len() {
        1 => Ok(matches[0]),
        0 => Err(format!(
            "لا يوجد مقرر مطابق لـ «{raw}». المقررات المتاحة: {}",
            course_names(courses)
        )),
        _ => Err(format!(
            "وجدت أكثر من مقرر مطابق لـ «{raw}»: {}. حدّد الاسم بدقة أكبر.",
            matches
                .iter()
                .map(|c| format!("{} ({})", c.name, c.code))
                .collect::<Vec<_>>()
                .join("، ")
        )),
    }
}

// --------------------------------------------------------------- freshness

fn freshness_map(c: &CachedData, section: Section) -> Map<String, Value> {
    let fetched = c.fetched_at(section);
    let has = fetched.is_some();
    let status = c
        .status_for(section)
        .map(|s| s.status.clone())
        .unwrap_or_else(|| {
            if has {
                "cached".to_string()
            } else {
                "missing".to_string()
            }
        });
    let mut m = Map::new();
    m.insert("status".into(), json!(status));
    m.insert("hasData".into(), json!(has));
    m.insert("fetchedAt".into(), json!(fmt_ts(fetched)));
    m.insert("ageHours".into(), json!(fetched.map(age_hours)));
    if let Some(st) = c.status_for(section) {
        if let Some(msg) = &st.message {
            m.insert("message".into(), json!(msg));
        }
    }
    m
}

/// Freshness/status of one section.
pub fn freshness(c: &CachedData, section: Section) -> Value {
    Value::Object(freshness_map(c, section))
}

fn freshness_all(c: &CachedData) -> Value {
    let mut arr = Vec::new();
    for section in Section::ALL {
        let mut m = freshness_map(c, section);
        m.insert("section".into(), json!(section.key()));
        arr.push(Value::Object(m));
    }
    Value::Array(arr)
}

// ------------------------------------------------------------ shape: pages

/// Compact overview of everything known about the student. Contains no
/// personal identifiers when `redact` is true.
pub fn shape_overview(
    c: &CachedData,
    today: NaiveDate,
    redact: bool,
    include_contact: bool,
) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    out.insert("today".into(), json!(today.format("%Y-%m-%d").to_string()));

    if let Some(d) = &c.dashboard {
        let mut profile = Map::new();
        profile.insert(
            "department".into(),
            non_empty_or_null(&d.profile.department),
        );
        profile.insert("term".into(), non_empty_or_null(&d.profile.term));
        if !redact {
            profile.insert("fullName".into(), json!(d.profile.full_name));
            profile.insert("studentId".into(), json!(d.profile.student_id));
            profile.insert("sequenceNumber".into(), json!(d.profile.sequence_number));
            profile.insert("birthDate".into(), json!(d.profile.birth_date));
            profile.insert("phone".into(), json!(d.profile.phone));
            profile.insert("email".into(), json!(d.profile.email));
        }
        out.insert("profile".into(), Value::Object(profile));
        out.insert(
            "metrics".into(),
            serde_json::to_value(&d.metrics).unwrap_or_else(|_| json!([])),
        );
        out.insert(
            "metricsSummary".into(),
            serde_json::to_value(&d.metrics_typed).unwrap_or_else(|_| json!({})),
        );
        out.insert(
            "panels".into(),
            serde_json::to_value(&d.panels).unwrap_or_else(|_| json!([])),
        );
    }

    if let Some(page) = &c.courses {
        let units: u32 = page.courses.iter().filter_map(|c| c.units).sum();
        let lectures: usize = page.courses.iter().map(|c| c.lectures.len()).sum();
        let items: usize = page.courses.iter().map(|c| c.coursework.len()).sum();
        let max: f64 = page
            .courses
            .iter()
            .filter_map(|c| c.coursework_total.as_ref().and_then(|t| t.max_score))
            .sum();
        let earned: f64 = page
            .courses
            .iter()
            .filter_map(|c| c.coursework_total.as_ref().and_then(|t| t.earned_score))
            .sum();
        out.insert(
            "coursesSummary".into(),
            json!({
                "term": page.term,
                "courseCount": page.courses.len(),
                "totalUnits": units,
                "lectureCount": lectures,
                "courseworkCount": items,
                "courseworkMax": round2(max),
                "courseworkEarned": round2(earned),
            }),
        );
    }

    if let Some(exams) = &c.exams {
        let shaped = shape_exams(exams, today);
        out.insert(
            "examsSummary".into(),
            json!({
                "term": exams.term,
                "scheduledCount": exams.scheduled_count,
                "unpublished": exams.unpublished,
                "count": exams.exams.len(),
                "nextExam": shaped.get("nextExam").cloned().unwrap_or(Value::Null),
                "message": shaped.get("message").cloned().unwrap_or(Value::Null),
                "warnings": exams.warnings,
            }),
        );
    }

    if let Some(t) = &c.transcript {
        out.insert(
            "transcriptSummary".into(),
            json!({
                "finalGpa": t.summary.final_gpa,
                "finalGpaText": t.summary.final_gpa_text,
                "completedCourses": t.summary.completed_courses,
                "completedUnits": t.summary.completed_units,
                "registeredCourses": t.summary.registered_courses,
                "registeredUnits": t.summary.registered_units,
                "termsCount": t.terms.len(),
                "major": t.major,
            }),
        );
    }

    if let Some(p) = &c.plan {
        out.insert(
            "planSummary".into(),
            json!({
                "completionPercent": p.completion_percent,
                "completionText": p.completion_text,
                "remainingText": p.remaining_text,
                "itemsCount": p.items.len(),
                "empty": p.empty,
            }),
        );
    }

    if include_contact {
        if let Some(cm) = &c.contact {
            out.insert(
                "contactSummary".into(),
                json!({
                    "messageCount": cm.message_count,
                    "messages": cm.messages.len(),
                }),
            );
        }
    }

    out.insert("freshness".into(), freshness_all(c));
    Value::Object(out)
}

fn slot_start(slots: &[String], idx: usize) -> String {
    slots
        .get(idx)
        .and_then(|s| s.split(" - ").next())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn slot_end(slots: &[String], idx: usize) -> String {
    slots
        .get(idx)
        .and_then(|s| s.rsplit(" - ").next())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Weekly timetable. When `day` is set, only that day is returned.
pub fn shape_timetable(t: &Timetable, day: Option<&str>) -> Result<Value, String> {
    let mut all_days: Vec<(String, Vec<Value>)> = Vec::new();
    for d in &t.days {
        let mut sessions = Vec::new();
        for cell in &d.cells {
            if cell.entries.is_empty() {
                continue;
            }
            let start = slot_start(&t.slots, cell.start_slot);
            let end = slot_end(&t.slots, cell.start_slot + cell.span.saturating_sub(1));
            let time = if start.is_empty() || end.is_empty() {
                Value::Null
            } else {
                json!(format!("{start} - {end}"))
            };
            for e in &cell.entries {
                sessions.push(json!({
                    "time": time,
                    "startTime": start,
                    "endTime": end,
                    "course": e.course,
                    "kind": e.kind,
                    "groupRoom": e.group_room,
                    "details": e.details,
                    "slotCount": cell.span,
                }));
            }
        }
        all_days.push((d.day.clone(), sessions));
    }

    let selected: Vec<(String, Vec<Value>)> = match day {
        Some(q) => {
            let nq = normalize_ar(q);
            let found: Vec<(String, Vec<Value>)> = all_days
                .iter()
                .filter(|(name, _)| {
                    let n = normalize_ar(name);
                    n == nq || n.contains(&nq) || nq.contains(&n)
                })
                .cloned()
                .collect();
            if found.is_empty() {
                let days = t
                    .days
                    .iter()
                    .map(|d| d.day.as_str())
                    .collect::<Vec<_>>()
                    .join("، ");
                return Err(format!("لا يوجد يوم «{q}» في الجدول. الأيام المتاحة: {days}"));
            }
            found
        }
        None => all_days,
    };

    let total_sessions: usize = selected.iter().map(|(_, s)| s.len()).sum();
    let days_json: Vec<Value> = selected
        .iter()
        .map(|(name, sessions)| {
            json!({
                "day": name,
                "sessionCount": sessions.len(),
                "sessions": sessions,
            })
        })
        .collect();

    Ok(json!({
        "ok": true,
        "term": t.term,
        "slots": t.slots,
        "dayFilter": day,
        "totalSessions": total_sessions,
        "days": days_json,
    }))
}

/// Final exam schedule with server-computed countdowns.
pub fn shape_exams(e: &ExamSchedule, today: NaiveDate) -> Value {
    let mut rows: Vec<(Option<NaiveDate>, Value)> = Vec::new();
    for ex in &e.exams {
        let date = ex.date.as_deref().and_then(parse_portal_date);
        let days_until = date.map(|d| (d - today).num_days());
        rows.push((
            date,
            json!({
                "index": ex.index,
                "dayLabel": ex.day_label,
                "weekday": ex.weekday,
                "date": date.map(|d| d.format("%Y-%m-%d").to_string()),
                "dateRaw": ex.date,
                "daysUntil": days_until,
                "countdown": days_until.map(countdown_ar),
                "courseCode": ex.course_code,
                "courseName": ex.course_name,
            }),
        ));
    }
    rows.sort_by(|a, b| match (a.0, b.0) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    let next_exam = rows
        .iter()
        .find(|(d, _)| d.map(|d| d >= today).unwrap_or(false))
        .map(|(_, v)| v.clone())
        .unwrap_or(Value::Null);

    json!({
        "ok": true,
        "term": e.term,
        "unpublished": e.unpublished,
        "scheduledCount": e.scheduled_count,
        "count": rows.len(),
        "nextExam": next_exam,
        "exams": rows.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "warnings": e.warnings,
        "message": e.message,
    })
}

fn attendance_stats_json(c: &Course) -> Value {
    let stats: Vec<Value> = c
        .attendance_stats
        .iter()
        .map(|s| {
            json!({
                "label": s.label,
                "percentText": s.percent_text,
                "percent": s.percent,
                "registeredHours": s.registered_hours,
                "presentHours": s.present,
                "absentHours": s.absent,
                "unrecordedHours": s.unrecorded,
            })
        })
        .collect();
    Value::Array(stats)
}

fn lecture_counts(c: &Course) -> Value {
    let present = c
        .lectures
        .iter()
        .filter(|l| l.attendance == AttendanceStatus::Present)
        .count();
    let absent = c
        .lectures
        .iter()
        .filter(|l| l.attendance == AttendanceStatus::Absent)
        .count();
    let other = c.lectures.len().saturating_sub(present + absent);
    json!({
        "total": c.lectures.len(),
        "present": present,
        "absent": absent,
        "other": other,
    })
}

fn coursework_total_json(c: &Course) -> Value {
    if let Some(t) = &c.coursework_total {
        let max = t.max_score;
        let earned = t.earned_score;
        let percent = match (earned, max) {
            (Some(e), Some(m)) if m > 0.0 => Some(round2(e / m * 100.0)),
            _ => None,
        };
        return json!({
            "max": max,
            "earned": earned,
            "percent": percent,
            "maxText": t.max_text,
            "earnedText": t.earned_text,
        });
    }
    // Fallback: sum the items when the portal didn't render a total row.
    let max: Option<f64> = c
        .coursework
        .iter()
        .filter_map(|i| i.max_score)
        .reduce(|a, b| a + b);
    let Some(max) = max else {
        return Value::Null;
    };
    let earned: f64 = c.coursework.iter().filter_map(|i| i.earned_score).sum();
    json!({
        "max": max,
        "earned": earned,
        "percent": if max > 0.0 { Some(round2(earned / max * 100.0)) } else { None },
        "maxText": max.to_string(),
        "earnedText": earned.to_string(),
        "derived": true,
    })
}

/// Courses list with per-course summaries (no lecture lists).
pub fn shape_courses(page: &CoursesPage) -> Value {
    let courses: Vec<Value> = page
        .courses
        .iter()
        .map(|c| {
            json!({
                "key": c.key,
                "code": c.code,
                "name": c.name,
                "units": c.units,
                "unitsText": c.units_text,
                "theoryGroup": c.theory_group,
                "practicalGroup": c.practical_group,
                "attendanceStats": attendance_stats_json(c),
                "lectureCounts": lecture_counts(c),
                "courseworkCount": c.coursework.len(),
                "courseworkTotal": coursework_total_json(c),
            })
        })
        .collect();
    let units: u32 = page.courses.iter().filter_map(|c| c.units).sum();
    let lectures: usize = page.courses.iter().map(|c| c.lectures.len()).sum();
    let coursework: usize = page.courses.iter().map(|c| c.coursework.len()).sum();
    json!({
        "ok": true,
        "term": page.term,
        "summary": page.summary,
        "totals": {"courses": page.courses.len(), "units": units, "lectures": lectures, "coursework": coursework},
        "courses": courses,
    })
}

/// Attendance summary for all courses, or details for one course.
pub fn shape_attendance(page: &CoursesPage, query: Option<&str>) -> Result<Value, String> {
    if let Some(q) = query {
        let c = find_course(&page.courses, q)?;
        let absent_lectures: Vec<Value> = c
            .lectures
            .iter()
            .filter(|l| l.attendance == AttendanceStatus::Absent)
            .map(|l| {
                json!({
                    "index": l.index,
                    "title": l.title,
                    "date": l.date,
                    "kind": l.kind,
                    "hours": l.hours,
                })
            })
            .collect();
        return Ok(json!({
            "ok": true,
            "term": page.term,
            "course": {
                "key": c.key,
                "code": c.code,
                "name": c.name,
                "units": c.units,
                "theoryGroup": c.theory_group,
                "practicalGroup": c.practical_group,
            },
            "stats": attendance_stats_json(c),
            "lectureCounts": lecture_counts(c),
            "absentLectures": absent_lectures,
        }));
    }

    let mut total_registered = 0u32;
    let mut total_present = 0u32;
    let mut total_absent = 0u32;
    let mut total_unrecorded = 0u32;
    let mut rows = Vec::new();
    for c in &page.courses {
        let mut r = 0u32;
        let mut p = 0u32;
        let mut a = 0u32;
        let mut u = 0u32;
        for s in &c.attendance_stats {
            r += s.registered_hours.unwrap_or(0);
            p += s.present.unwrap_or(0);
            a += s.absent.unwrap_or(0);
            u += s.unrecorded.unwrap_or(0);
        }
        total_registered += r;
        total_present += p;
        total_absent += a;
        total_unrecorded += u;
        let computed = if r > 0 {
            Some(round2(a as f64 / r as f64 * 100.0))
        } else {
            None
        };
        rows.push(json!({
            "key": c.key,
            "code": c.code,
            "name": c.name,
            "units": c.units,
            "stats": attendance_stats_json(c),
            "totals": {
                "registeredHours": r,
                "presentHours": p,
                "absentHours": a,
                "unrecordedHours": u,
                "computedAbsencePercent": computed,
            },
            "lectureCounts": lecture_counts(c),
        }));
    }
    let overall = if total_registered > 0 {
        Some(round2(
            total_absent as f64 / total_registered as f64 * 100.0,
        ))
    } else {
        None
    };
    Ok(json!({
        "ok": true,
        "term": page.term,
        "overall": {
            "registeredHours": total_registered,
            "presentHours": total_present,
            "absentHours": total_absent,
            "unrecordedHours": total_unrecorded,
            "computedAbsencePercent": overall,
        },
        "courses": rows,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LectureFilter {
    All,
    Present,
    Absent,
    Upcoming,
}

fn parse_lecture_filter(raw: &str) -> Result<LectureFilter, String> {
    let n = normalize_ar(raw);
    match n.as_str() {
        "" | "all" | "الكل" | "كل" | "جميع" => Ok(LectureFilter::All),
        "present" | "حاضر" | "حضور" | "حاضره" | "الحضور" => {
            Ok(LectureFilter::Present)
        }
        "absent" | "غائب" | "غايب" | "غايبه" | "غياب" | "الغياب" => {
            Ok(LectureFilter::Absent)
        }
        "upcoming" | "قادم" | "قادمه" | "مستقبل" | "القادمه" | "future" => {
            Ok(LectureFilter::Upcoming)
        }
        other => Err(format!(
            "قيمة تصفية غير معروفة: «{other}». القيم المتاحة: all أو present أو absent أو upcoming."
        )),
    }
}

/// Lectures of one course, optionally filtered.
pub fn shape_lectures(
    page: &CoursesPage,
    course_query: &str,
    filter_raw: &str,
    today: NaiveDate,
) -> Result<Value, String> {
    let c = find_course(&page.courses, course_query)?;
    let filter = parse_lecture_filter(filter_raw)?;

    let mut rows = Vec::new();
    for l in &c.lectures {
        let date = parse_portal_date(&l.date);
        let status = match date {
            Some(d) if d > today => "upcoming",
            Some(d) if d == today => "today",
            Some(_) => "past",
            None => "unknown",
        };
        let attendance = match l.attendance {
            AttendanceStatus::Present => "present",
            AttendanceStatus::Absent => "absent",
            AttendanceStatus::Other => "other",
        };
        let keep = match filter {
            LectureFilter::All => true,
            LectureFilter::Present => l.attendance == AttendanceStatus::Present,
            LectureFilter::Absent => l.attendance == AttendanceStatus::Absent,
            LectureFilter::Upcoming => status == "upcoming" || status == "today",
        };
        if !keep {
            continue;
        }
        rows.push(json!({
            "index": l.index,
            "title": l.title,
            "date": l.date,
            "kind": l.kind,
            "hours": l.hours,
            "attendance": attendance,
            "attendanceText": l.attendance_text,
            "notes": l.notes,
            "timeStatus": status,
        }));
    }

    let filter_name = match filter {
        LectureFilter::All => "all",
        LectureFilter::Present => "present",
        LectureFilter::Absent => "absent",
        LectureFilter::Upcoming => "upcoming",
    };
    Ok(json!({
        "ok": true,
        "course": {"key": c.key, "code": c.code, "name": c.name},
        "filter": filter_name,
        "count": rows.len(),
        "counts": lecture_counts(c),
        "lectures": rows,
    }))
}

/// Coursework items for one course or all courses.
pub fn shape_coursework(page: &CoursesPage, query: Option<&str>) -> Result<Value, String> {
    let build_course = |c: &Course| -> Value {
        let items: Vec<Value> = c
            .coursework
            .iter()
            .map(|i| {
                json!({
                    "index": i.index,
                    "title": i.title,
                    "kind": i.kind,
                    "max": i.max_score,
                    "earned": i.earned_score,
                    "maxText": i.max_text,
                    "earnedText": i.earned_text,
                })
            })
            .collect();
        json!({
            "key": c.key,
            "code": c.code,
            "name": c.name,
            "items": items,
            "total": coursework_total_json(c),
        })
    };

    if let Some(q) = query {
        let c = find_course(&page.courses, q)?;
        let value = build_course(c);
        let count = c.coursework.len();
        return Ok(json!({
            "ok": true,
            "term": page.term,
            "course": value,
            "count": count,
            "note": if count == 0 { Some("لم تُرصد أعمال فصل لهذا المقرر بعد.") } else { None },
        }));
    }

    let rows: Vec<Value> = page.courses.iter().map(build_course).collect();
    Ok(json!({
        "ok": true,
        "term": page.term,
        "summary": page.summary,
        "count": rows.len(),
        "courses": rows,
    }))
}

/// Transcript without personal identifiers.
pub fn shape_transcript(t: &Transcript) -> Value {
    let terms: Vec<Value> = t
        .terms
        .iter()
        .map(|term| {
            let total_units: f64 = term.courses.iter().filter_map(|c| c.units).sum();
            let total_points: f64 = term.courses.iter().filter_map(|c| c.points).sum();
            let courses: Vec<Value> = term
                .courses
                .iter()
                .map(|c| {
                    json!({
                        "code": c.code,
                        "name": c.name,
                        "units": c.units,
                        "unitsText": c.units_text,
                        "grade": c.grade,
                        "gradeValue": c.grade_value,
                        "points": c.points,
                        "pointsText": c.points_text,
                    })
                })
                .collect();
            json!({
                "name": term.name,
                "note": term.note,
                "coursesCount": term.courses.len(),
                "totalUnits": round2(total_units),
                "totalPoints": round2(total_points),
                "courses": courses,
            })
        })
        .collect();
    let s = &t.summary;
    json!({
        "ok": true,
        "major": t.major,
        "summary": {
            "finalGpa": s.final_gpa,
            "finalGpaText": s.final_gpa_text,
            "registeredCourses": s.registered_courses,
            "completedCourses": s.completed_courses,
            "registeredUnits": s.registered_units,
            "completedUnits": s.completed_units,
            "pairs": s.pairs,
        },
        "termsCount": terms.len(),
        "terms": terms,
    })
}

/// Required-courses plan. Identity fields are dropped when `redact` is true.
pub fn shape_plan(p: &RequiredPlan, redact: bool) -> Value {
    let items: Vec<Value> = p
        .items
        .iter()
        .map(|i| {
            json!({
                "index": i.index,
                "code": i.code,
                "name": i.name,
                "completion": i.completion,
                "availability": i.availability,
                "state": i.state,
                "links": i.links.iter().map(|l| json!({"text": l.text, "href": l.href})).collect::<Vec<_>>(),
            })
        })
        .collect();
    let identity = if redact {
        json!([])
    } else {
        serde_json::to_value(&p.identity).unwrap_or_else(|_| json!([]))
    };
    json!({
        "ok": true,
        "stats": p.stats,
        "completionPercent": p.completion_percent,
        "completionText": p.completion_text,
        "remainingText": p.remaining_text,
        "identity": identity,
        "itemsCount": items.len(),
        "items": items,
        "empty": p.empty,
        "emptyMessage": p.empty_message,
    })
}

/// Contact page without student identity fields.
pub fn shape_contact(p: &ContactPage) -> Value {
    let messages: Vec<Value> = p
        .messages
        .iter()
        .map(|m| {
            json!({
                "from": m.from,
                "body": m.body,
                "meta": m.meta,
            })
        })
        .collect();
    json!({
        "ok": true,
        "messageCount": p.message_count,
        "count": messages.len(),
        "messages": messages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_normalization_and_course_matching() {
        assert_eq!(normalize_ar("  الإثنين "), "الاثنين");
        assert_eq!(normalize_ar("أسس رياضة"), normalize_ar("اسس رياضه"));
        assert_eq!(normalize_ar("رياضة ١"), "رياضه 1");

        let mk = |key: &str, code: &str, name: &str| Course {
            key: key.into(),
            code: code.into(),
            name: name.into(),
            ..Default::default()
        };
        let courses = vec![
            mk("101102", "ع26101", "أسس رياضة"),
            mk("101103", "ع26102", "رياضة 1"),
            mk("101104", "ع26103", "برمجة 1"),
        ];
        assert_eq!(find_course(&courses, "رياضة 1").unwrap().code, "ع26102");
        assert_eq!(find_course(&courses, "ع26103").unwrap().name, "برمجة 1");
        assert_eq!(find_course(&courses, "101102").unwrap().name, "أسس رياضة");
        assert_eq!(find_course(&courses, "اسس رياضه").unwrap().code, "ع26101");
        assert_eq!(find_course(&courses, "برمجة").unwrap().code, "ع26103");
        let err = find_course(&courses, "رياضة").unwrap_err();
        assert!(err.contains("أكثر من مقرر"), "{err}");
        let err = find_course(&courses, "كيمياء").unwrap_err();
        assert!(err.contains("لا يوجد مقرر"), "{err}");
        assert!(find_course(&courses, "  ").is_err());
    }

    #[test]
    fn portal_dates_parse() {
        assert_eq!(
            parse_portal_date("02/01/2027"),
            NaiveDate::from_ymd_opt(2027, 1, 2)
        );
        assert_eq!(
            parse_portal_date("2026-10-01"),
            NaiveDate::from_ymd_opt(2026, 10, 1)
        );
        assert_eq!(parse_portal_date("bad"), None);
        assert_eq!(parse_portal_date("31/02/2027"), None);
    }

    #[test]
    fn countdown_phrases() {
        assert_eq!(countdown_ar(0), "اليوم");
        assert_eq!(countdown_ar(1), "غداً");
        assert_eq!(countdown_ar(2), "بعد يومين");
        assert_eq!(countdown_ar(5), "بعد 5 أيام");
        assert_eq!(countdown_ar(12), "بعد 12 يوماً");
        assert!(countdown_ar(-2).contains("مضى"));
    }

    #[test]
    fn lecture_filter_synonyms() {
        assert_eq!(parse_lecture_filter("all").unwrap(), LectureFilter::All);
        assert_eq!(parse_lecture_filter("الكل").unwrap(), LectureFilter::All);
        assert_eq!(parse_lecture_filter("غائب").unwrap(), LectureFilter::Absent);
        assert_eq!(
            parse_lecture_filter("حضور").unwrap(),
            LectureFilter::Present
        );
        assert_eq!(
            parse_lecture_filter("القادمة").unwrap(),
            LectureFilter::Upcoming
        );
        assert!(parse_lecture_filter("xyz").is_err());
    }
}
