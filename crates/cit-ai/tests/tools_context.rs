//! Tool outputs, context compaction and privacy are validated against the
//! anonymized real portal fixtures.

mod common;

use std::sync::Arc;

use chrono::NaiveDate;

use cit_ai::context::{build_compact_context, COMPACT_CONTEXT_BUDGET};
use cit_ai::tools::{shape_overview, ToolBackend, ToolEngine};

use cit_core::parsers::parse_contact;

use common::{cached_from_fixtures, read_fixture, RecordingBackend};

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn engine_for(
    backend: Arc<RecordingBackend>,
    today: NaiveDate,
    redact: bool,
    contact: bool,
) -> ToolEngine {
    let b: Arc<dyn ToolBackend> = backend;
    ToolEngine::new(b, redact, contact, today)
}

#[test]
fn overview_shape_has_computed_summaries_and_respects_redaction() {
    let data = cached_from_fixtures();
    let today = day(2026, 12, 28);

    let redacted = shape_overview(&data, today, true, false);
    let text = redacted.to_string();
    assert!(!text.contains("طالب تجريبي"), "name leaked: {text}");
    assert!(!text.contains("999999999"), "student id leaked");
    assert!(!text.contains("student@example.com"), "email leaked");
    assert!(redacted["profile"].get("fullName").is_none());
    assert!(redacted["profile"].get("studentId").is_none());

    assert_eq!(redacted["profile"]["term"], "خريف 2027/26");
    assert_eq!(redacted["coursesSummary"]["courseCount"], 6);
    assert_eq!(redacted["coursesSummary"]["totalUnits"], 16);
    assert_eq!(redacted["coursesSummary"]["lectureCount"], 115);
    assert_eq!(redacted["coursesSummary"]["courseworkCount"], 25);
    assert_eq!(redacted["examsSummary"]["count"], 6);
    assert_eq!(redacted["examsSummary"]["unpublished"], false);
    assert_eq!(redacted["examsSummary"]["nextExam"]["date"], "2027-01-02");
    assert_eq!(redacted["examsSummary"]["nextExam"]["daysUntil"], 5);
    assert_eq!(
        redacted["examsSummary"]["nextExam"]["countdown"],
        "بعد 5 أيام"
    );
    assert_eq!(redacted["transcriptSummary"]["termsCount"], 1);
    assert_eq!(redacted["planSummary"]["empty"], true);
    assert_eq!(redacted["metricsSummary"]["absencePercent"], 38.43);
    assert_eq!(redacted["metricsSummary"]["absenceHours"], 93);
    assert!(redacted.get("contactSummary").is_none());

    // Freshness list carries the blocked result status.
    let freshness = redacted["freshness"].as_array().unwrap();
    let result = freshness.iter().find(|f| f["section"] == "result").unwrap();
    assert_eq!(result["status"], "blocked");
    assert!(result["message"]
        .as_str()
        .unwrap()
        .contains("نموذج التقييم"));
    let exams = freshness.iter().find(|f| f["section"] == "exams").unwrap();
    assert_eq!(exams["status"], "fresh");
    assert_eq!(exams["hasData"], true);

    // Without redaction the identity fields are present.
    let open = shape_overview(&data, today, false, true);
    assert_eq!(open["profile"]["fullName"], "طالب تجريبي");
    assert_eq!(open["profile"]["studentId"], "999999999");
    assert_eq!(open["contactSummary"]["messageCount"], 0);
}

#[tokio::test]
async fn tool_outputs_from_real_data() {
    let backend = Arc::new(RecordingBackend::new(cached_from_fixtures()));
    let engine = engine_for(backend.clone(), day(2026, 12, 28), true, false);

    // Definitions: 15 tools without contact, 16 with contact.
    let defs = engine.definitions();
    let names: Vec<&str> = defs
        .iter()
        .map(|d| d["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "get_overview",
            "get_timetable",
            "get_exams",
            "list_courses",
            "get_attendance",
            "get_lectures",
            "get_coursework",
            "get_transcript",
            "get_plan",
            "get_today_briefing",
            "evaluate_absence",
            "get_announcements",
            "simulate_gpa",
            "sync_now",
            "navigate"
        ]
    );
    let with_contact = engine_for(backend.clone(), day(2026, 12, 28), true, true);
    assert_eq!(with_contact.definitions().len(), 16);

    // get_overview
    let out = engine.execute("get_overview", &serde_json::json!({})).await;
    assert!(out.ok);
    assert_eq!(out.data["profile"]["term"], "خريف 2027/26");
    assert!(out.summary.contains("6 مقررات"));
    assert!(!out.data.to_string().contains("طالب تجريبي"));

    // get_timetable: full week, day filter and error.
    let out = engine
        .execute("get_timetable", &serde_json::json!({}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["days"].as_array().unwrap().len(), 6);
    assert!(out.data["totalSessions"].as_u64().unwrap() >= 6);
    let out = engine
        .execute("get_timetable", &serde_json::json!({"day": "السبت"}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["days"].as_array().unwrap().len(), 1);
    assert_eq!(out.data["days"][0]["day"], "السبت");
    // Tolerant Arabic matching (no hamza).
    let out = engine
        .execute("get_timetable", &serde_json::json!({"day": "الاحد"}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["days"][0]["day"], "الأحد");
    let out = engine
        .execute("get_timetable", &serde_json::json!({"day": "الجمعة"}))
        .await;
    assert!(!out.ok);
    assert!(out.summary.contains("الأيام المتاحة"));

    // get_exams: sorted, countdown computed in Rust.
    let out = engine.execute("get_exams", &serde_json::json!({})).await;
    assert!(out.ok);
    assert_eq!(out.data["count"], 6);
    let exams = out.data["exams"].as_array().unwrap();
    assert_eq!(exams[0]["date"], "2027-01-02");
    assert_eq!(exams[0]["daysUntil"], 5);
    assert_eq!(exams[0]["courseName"], "رياضة 1");
    assert_eq!(exams[5]["date"], "2027-01-14");
    assert_eq!(exams[5]["daysUntil"], 17);
    assert_eq!(out.data["nextExam"]["date"], "2027-01-02");

    // Day of the exam -> "اليوم"; after all exams -> null next exam.
    let on_exam_day = engine_for(backend.clone(), day(2027, 1, 2), true, false);
    let out = on_exam_day
        .execute("get_exams", &serde_json::json!({}))
        .await;
    assert_eq!(out.data["nextExam"]["date"], "2027-01-02");
    assert_eq!(out.data["nextExam"]["daysUntil"], 0);
    assert_eq!(out.data["nextExam"]["countdown"], "اليوم");
    let after = engine_for(backend.clone(), day(2027, 2, 1), true, false);
    let out = after.execute("get_exams", &serde_json::json!({})).await;
    assert!(out.data["nextExam"].is_null());

    // list_courses
    let out = engine.execute("list_courses", &serde_json::json!({})).await;
    assert!(out.ok);
    assert_eq!(out.data["totals"]["courses"], 6);
    assert_eq!(out.data["totals"]["units"], 16);
    assert_eq!(out.data["totals"]["lectures"], 115);
    assert_eq!(out.data["totals"]["coursework"], 25);
    let courses = out.data["courses"].as_array().unwrap();
    let sum_cw: u64 = courses
        .iter()
        .map(|c| c["courseworkCount"].as_u64().unwrap())
        .sum();
    assert_eq!(sum_cw, 25);
    for c in courses {
        assert!(c["attendanceStats"].is_array());
        assert!(c["lectureCounts"]["total"].as_u64().unwrap() > 0);
        assert!(c["units"].as_u64().unwrap() > 0);
    }

    // get_attendance: all and one course (tolerant name lookup).
    let out = engine
        .execute("get_attendance", &serde_json::json!({}))
        .await;
    assert!(out.ok);
    let overall = &out.data["overall"];
    let reg = overall["registeredHours"].as_f64().unwrap();
    let absent = overall["absentHours"].as_f64().unwrap();
    assert!(reg > 0.0 && absent > 0.0);
    let computed = overall["computedAbsencePercent"].as_f64().unwrap();
    assert!((computed - (absent / reg * 100.0)).abs() < 0.02);
    let out = engine
        .execute("get_attendance", &serde_json::json!({"course": "رياضه 1"}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["course"]["code"], "ع26102");
    assert_eq!(out.data["course"]["name"], "رياضة 1");
    assert!(out.data["stats"].as_array().unwrap().len() >= 2);
    let out = engine
        .execute("get_attendance", &serde_json::json!({"course": "كيمياء"}))
        .await;
    assert!(!out.ok);
    assert!(out.summary.contains("لا يوجد مقرر"));

    // get_lectures: counts agree with list_courses and filters work.
    let all = engine
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "رياضة 1", "filter": "all"}),
        )
        .await;
    assert!(all.ok);
    let total = all.data["count"].as_u64().unwrap();
    assert_eq!(all.data["counts"]["total"].as_u64().unwrap(), total);
    assert!(total > 0);
    let present = engine
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "ع26102", "filter": "present"}),
        )
        .await;
    let absent_l = engine
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "101103", "filter": "absent"}),
        )
        .await;
    assert_eq!(
        present.data["count"].as_u64().unwrap(),
        all.data["counts"]["present"].as_u64().unwrap()
    );
    assert_eq!(
        absent_l.data["count"].as_u64().unwrap(),
        all.data["counts"]["absent"].as_u64().unwrap()
    );
    // Far in the past none upcoming; far before the term all upcoming.
    let past = engine_for(backend.clone(), day(2030, 1, 1), true, false);
    let out = past
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "رياضة 1", "filter": "upcoming"}),
        )
        .await;
    assert_eq!(out.data["count"], 0);
    let early = engine_for(backend.clone(), day(2020, 1, 1), true, false);
    let out = early
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "رياضة 1", "filter": "upcoming"}),
        )
        .await;
    assert_eq!(out.data["count"].as_u64().unwrap(), total);
    let out = engine
        .execute(
            "get_lectures",
            &serde_json::json!({"course": "رياضة 1", "filter": "xyz"}),
        )
        .await;
    assert!(!out.ok);
    let out = engine.execute("get_lectures", &serde_json::json!({})).await;
    assert!(!out.ok);

    // get_coursework
    let out = engine
        .execute("get_coursework", &serde_json::json!({"course": "برمجة"}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["course"]["code"], "ع26103");
    assert!(out.data["course"]["items"].is_array());
    let out = engine
        .execute("get_coursework", &serde_json::json!({}))
        .await;
    assert!(out.ok);
    let total_items: usize = out.data["courses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["items"].as_array().unwrap().len())
        .sum();
    assert_eq!(total_items, 25);

    // get_transcript & get_plan
    let out = engine
        .execute("get_transcript", &serde_json::json!({}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["termsCount"], 1);
    assert!(out.data["terms"][0]["coursesCount"].as_u64().unwrap() > 0);
    let out = engine.execute("get_plan", &serde_json::json!({})).await;
    assert!(out.ok);
    assert_eq!(out.data["empty"], true);
    assert_eq!(out.data["itemsCount"], 0);

    // Contact is opt-in.
    let out = engine
        .execute("get_contact_messages", &serde_json::json!({}))
        .await;
    assert!(!out.ok);
    let out = with_contact
        .execute("get_contact_messages", &serde_json::json!({}))
        .await;
    assert!(out.ok);
    assert_eq!(out.data["count"], 0);

    // sync_now delegates to the backend.
    let out = engine.execute("sync_now", &serde_json::json!({})).await;
    assert!(out.ok);
    assert_eq!(out.data["ok"], true);
    assert_eq!(out.data["freshSections"].as_array().unwrap().len(), 3);
    assert_eq!(
        backend.sync_calls.load(std::sync::atomic::Ordering::SeqCst),
        1
    );

    // navigate rejects unknown screens and canonicalises course + tab.
    let out = engine
        .execute("navigate", &serde_json::json!({"screen": "nowhere"}))
        .await;
    assert!(!out.ok);
    assert!(out.summary.contains("شاشة غير معروفة"));
    let out = engine
        .execute(
            "navigate",
            &serde_json::json!({"screen": "courses", "params": {"course": "رياضه 1", "tab": "المحاضرات"}}),
        )
        .await;
    assert!(out.ok);
    let calls = backend.nav_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "courses");
    assert_eq!(calls[0].1["course"], "101103");
    assert_eq!(calls[0].1["courseName"], "رياضة 1");
    assert_eq!(calls[0].1["tab"], "lectures");
    let out = engine
        .execute(
            "navigate",
            &serde_json::json!({"screen": "timetable", "params": {"day": "السبت"}}),
        )
        .await;
    assert!(out.ok);
    let out = engine
        .execute(
            "navigate",
            &serde_json::json!({"screen": "courses", "params": {"course": "رياضة 1", "tab": "bogus"}}),
        )
        .await;
    assert!(!out.ok);

    // Unknown tools produce an error output, not a panic.
    let out = engine
        .execute("delete_everything", &serde_json::json!({}))
        .await;
    assert!(!out.ok);
    assert!(out.summary.contains("أداة غير معروفة"));
}

#[test]
fn contact_messages_fixture_is_parsed_and_shaped() {
    let mut data = cached_from_fixtures();
    let contact = parse_contact(&read_fixture("contact-messages.html")).expect("contact messages");
    assert!(!contact.messages.is_empty());
    let expected = contact.messages.len() as u64;
    data.contact = Some(contact);

    let summary = shape_overview(&data, day(2026, 12, 28), true, true);
    assert_eq!(
        summary["contactSummary"]["messages"].as_u64().unwrap(),
        expected
    );
    let hidden = shape_overview(&data, day(2026, 12, 28), true, false);
    assert!(hidden.get("contactSummary").is_none());

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let backend = Arc::new(RecordingBackend::new(data));
    let engine = engine_for(backend, day(2026, 12, 28), true, true);
    let out = rt.block_on(engine.execute("get_contact_messages", &serde_json::json!({})));
    assert!(out.ok);
    assert_eq!(out.data["count"].as_u64().unwrap(), expected);
    assert!(out.data["messages"][0].get("body").is_some());
}

#[test]
fn contact_messages_keep_free_text_but_hide_structured_identity() {
    let mut data = cached_from_fixtures();
    let mut contact =
        parse_contact(&read_fixture("contact-messages.html")).expect("contact messages");
    let pii = "طالب تجريبي 999999999 student@example.com 0912345678";
    contact.messages[0].from = "admin".into();
    contact.messages[0].author = Some("طالب تجريبي".into());
    contact.messages[0].body = format!("رسالة اختبار: {pii}");
    contact.messages[0].meta = vec![format!("بواسطة {pii}")];
    data.contact = Some(contact);

    let today = day(2026, 12, 28);

    // Contact is excluded by default even when the stored page contains PII.
    let hidden = build_compact_context(&data, today, true, false);
    let hidden_text = serde_json::to_string(&hidden).unwrap();
    assert!(hidden.get("contact").is_none());
    assert!(!hidden_text.contains("رسالة اختبار"));

    // Opting in sends the contact free text as-is, while structured identity
    // fields elsewhere stay redacted. This is the documented P2-01 policy.
    let included = build_compact_context(&data, today, true, true);
    let included_text = serde_json::to_string(&included).unwrap();
    assert!(included.get("contact").is_some());
    assert!(included_text.contains("رسالة اختبار"));
    assert!(included_text.contains("طالب تجريبي 999999999"));
    assert!(!included_text.contains("\"fullName\""));
    assert!(!included_text.contains("\"studentId\""));

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let backend = Arc::new(RecordingBackend::new(data));
    let off = engine_for(backend.clone(), today, true, false);
    let out = rt.block_on(off.execute("get_contact_messages", &serde_json::json!({})));
    assert!(!out.ok);
    assert!(!out.data.to_string().contains("رسالة اختبار"));

    let on = engine_for(backend, today, true, true);
    let out = rt.block_on(on.execute("get_contact_messages", &serde_json::json!({})));
    assert!(out.ok);
    let text = out.data.to_string();
    assert!(text.contains("رسالة اختبار"));
    assert!(text.contains("student@example.com"));
}

#[test]
fn compact_context_fits_budget_and_hides_identity_by_default() {
    let data = cached_from_fixtures();
    let today = day(2026, 12, 28);

    let value = build_compact_context(&data, today, true, false);
    let text = serde_json::to_string(&value).unwrap();
    assert!(
        text.len() <= COMPACT_CONTEXT_BUDGET,
        "compact context too large: {} chars",
        text.len()
    );
    for secret in [
        "طالب تجريبي",
        "999999999",
        "student@example.com",
        "2005-01-01",
        "1001",
    ] {
        assert!(
            !text.contains(secret),
            "leaked `{secret}` in compact context"
        );
    }
    assert!(value["overview"]["profile"]["term"] == "خريف 2027/26");
    assert!(value.get("timetable").is_some());
    assert!(value.get("exams").is_some());
    assert!(value.get("courses").is_some());
    assert!(value.get("transcript").is_some());
    assert!(value.get("plan").is_some());
    assert!(value.get("contact").is_none());

    // Courses keep enough detail for lecture/grade questions within the budget.
    let courses = value["courses"]["courses"].as_array().unwrap();
    assert_eq!(courses.len(), 6);
    let has_lectures = courses.iter().any(|c| c["lectures"].is_array());
    let omitted = courses.iter().all(|c| c["lecturesOmitted"] == true);
    assert!(
        has_lectures || omitted,
        "lecture info must exist in some form"
    );
    for c in courses {
        assert!(c["coursework"].is_array());
        assert!(c["attendanceStats"].is_array());
    }

    // Non-redacted mode includes the name.
    let open = build_compact_context(&data, today, false, true);
    assert!(open.to_string().contains("طالب تجريبي"));
    assert!(open.get("contact").is_some());
}
