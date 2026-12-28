//! Parser tests against real (anonymized) portal HTML snapshots in
//! `tests/fixtures`, plus small hand-written fixtures for edge states.

use cit_core::models::{AttendanceStatus, Section};
use cit_core::parsers::*;

const DASHBOARD: &str = include_str!("../../../tests/fixtures/dashboard.html");
const TIMETABLE: &str = include_str!("../../../tests/fixtures/timetable.html");
const EXAMS: &str = include_str!("../../../tests/fixtures/exams.html");
const EXAMS_UNPUBLISHED: &str = include_str!("../../../tests/fixtures/exams-unpublished.html");
const EXAMS_EMPTY: &str = include_str!("../../../tests/fixtures/exams-empty.html");
const COURSES: &str = include_str!("../../../tests/fixtures/courses.html");
const TRANSCRIPT: &str = include_str!("../../../tests/fixtures/transcript.html");
const PLAN: &str = include_str!("../../../tests/fixtures/plan.html");
const PLAN_ITEMS: &str = include_str!("../../../tests/fixtures/plan-items.html");
const CONTACT: &str = include_str!("../../../tests/fixtures/contact.html");
const CONTACT_MESSAGES: &str = include_str!("../../../tests/fixtures/contact-messages.html");
const RESULT: &str = include_str!("../../../tests/fixtures/result.html");

#[test]
fn dashboard_parses_profile_metrics_and_personal_panel() {
    let d = parse_dashboard(DASHBOARD).expect("dashboard parses");

    assert_eq!(d.profile.full_name, "طالب تجريبي");
    assert_eq!(d.profile.student_id, "999999999");
    assert_eq!(d.profile.department, "القسم العام");
    assert_eq!(d.profile.term, "خريف 2027/26");
    assert_eq!(d.profile.sequence_number.as_deref(), Some("1001"));
    assert_eq!(d.profile.birth_date.as_deref(), Some("2005-01-01"));
    assert_eq!(d.profile.email.as_deref(), Some("student@example.com"));
    // Empty <strong></strong> for the phone must become None.
    assert_eq!(d.profile.phone, None);
    assert_eq!(
        d.profile.photo_path.as_deref(),
        Some("admin/profilepics/erp-sample.png")
    );
    assert_eq!(d.csrf.as_deref(), Some("sample-csrf-token"));

    assert_eq!(d.metrics.len(), 9);
    assert_eq!(d.metrics[0].label, "المعدل التراكمي");
    assert_eq!(d.metrics[0].value, "—");

    let m = &d.metrics_typed;
    assert_eq!(m.gpa, None);
    assert_eq!(m.last_term_gpa, None);
    assert_eq!(m.completed_units, Some(0));
    assert_eq!(m.completed_courses, Some(0));
    assert_eq!(m.current_courses, Some(6));
    assert_eq!(m.current_units, Some(16));
    assert_eq!(m.recorded_lectures, Some(115));
    assert_eq!(m.absence_hours, Some(93));
    assert_eq!(m.absence_percent, Some(38.43));

    assert_eq!(d.panels.len(), 2);
    assert_eq!(d.panels[0].title, "إنجاز الخطة الدراسية");
    assert_eq!(d.panels[0].text, "لا توجد بيانات للخطة الدراسية.");
    assert_eq!(d.panels[1].title, "تطور المعدل عبر الفصول");
    assert_eq!(d.panels[1].text, "لا توجد نتائج معتمدة.");

    assert_eq!(d.personal.len(), 6);
    assert!(d
        .personal
        .iter()
        .any(|p| p.label == "رقم التسلسل" && p.value == "1001"));
}

#[test]
fn dashboard_rejects_login_page_or_garbage() {
    assert!(parse_dashboard("<html><body>login form</body></html>").is_err());
}

#[test]
fn timetable_parses_slots_days_and_entries() {
    let t = parse_timetable(TIMETABLE).expect("timetable parses");

    assert_eq!(t.student_name, "طالب تجريبي");
    assert_eq!(t.student_id, "999999999");
    assert_eq!(t.term, "خريف 2027/26");
    assert_eq!(t.slots.len(), 10);
    assert_eq!(t.slots[0], "08:30 - 09:30");
    assert_eq!(t.slots[9], "05:30 - 06:30");
    assert_eq!(t.days.len(), 6);
    let day_names: Vec<&str> = t.days.iter().map(|d| d.day.as_str()).collect();
    assert_eq!(
        day_names,
        vec!["السبت", "الأحد", "الإثنين", "الثلاثاء", "الإربعاء", "الخميس"]
    );

    // Saturday: one physics block spanning 3 slots starting at slot 3.
    let sat = &t.days[0];
    let physics = sat
        .cells
        .iter()
        .find(|c| !c.entries.is_empty())
        .expect("saturday has an entry");
    assert_eq!(physics.start_slot, 3);
    assert_eq!(physics.span, 3);
    assert_eq!(physics.entries.len(), 1);
    assert_eq!(physics.entries[0].course, "فيزياء 1");
    assert_eq!(physics.entries[0].kind.as_deref(), Some("نظري"));
    assert_eq!(physics.entries[0].group_room.as_deref(), Some("مج 3"));
    assert_eq!(
        physics.entries[0].details,
        vec!["نظري - مج 3".to_string(), "مقرر مشنرك 3".to_string()]
    );

    // Monday has two separate entries (theory + practical with room).
    let mon = &t.days[2];
    let non_empty: Vec<_> = mon.cells.iter().filter(|c| !c.entries.is_empty()).collect();
    assert_eq!(non_empty.len(), 2);
    assert_eq!(non_empty[0].entries[0].course, "رياضة 1");
    assert_eq!(non_empty[1].entries[0].course, "فيزياء 1");
    assert_eq!(non_empty[1].entries[0].kind.as_deref(), Some("عملي"));
    assert_eq!(non_empty[1].entries[0].group_room.as_deref(), Some("مج 5"));
}

#[test]
fn exams_parses_schedule() {
    let e = parse_exams(EXAMS).expect("exams parse");

    assert_eq!(e.term, "خريف 2027/26");
    assert_eq!(e.student_name, "طالب تجريبي");
    assert_eq!(e.student_id, "999999999");
    assert_eq!(e.scheduled_count, Some(6));
    assert!(!e.unpublished);
    assert_eq!(e.exams.len(), 6);

    let first = &e.exams[0];
    assert_eq!(first.index, Some(1));
    assert_eq!(first.day_label, "اليوم 1");
    assert_eq!(first.weekday.as_deref(), Some("السبت"));
    assert_eq!(first.date.as_deref(), Some("02/01/2027"));
    assert_eq!(first.course_code, "ع26102");
    assert_eq!(first.course_name, "رياضة 1");

    let last = e.exams.last().unwrap();
    assert_eq!(last.date.as_deref(), Some("14/01/2027"));
    assert_eq!(last.course_code, "ع26101");
    assert_eq!(last.course_name, "أسس رياضة");
}

#[test]
fn exams_unpublished_and_empty_states() {
    let e = parse_exams(EXAMS_UNPUBLISHED).expect("unpublished exam page parses");
    assert!(e.unpublished);
    assert!(e.exams.is_empty());
    assert_eq!(e.term, "ربيع 2026/27");
    assert_eq!(e.scheduled_count, Some(0));
    assert_eq!(e.warnings.len(), 1);
    let msg = e.message.expect("unpublished message");
    assert!(msg.contains("لم تُنشر مواعيد الامتحانات بعد"));

    let e2 = parse_exams(EXAMS_EMPTY).expect("empty exam page parses");
    assert!(!e2.unpublished);
    assert!(e2.exams.is_empty());
    assert!(e2.message.unwrap_or_default().contains("لا توجد مواعيد"));
}

#[test]
fn courses_parses_all_courses_lectures_and_coursework() {
    let c = parse_courses(COURSES).expect("courses parse");

    assert_eq!(c.term, "خريف 2027/26");
    assert_eq!(c.summary.len(), 4);
    assert_eq!(c.summary[0].label, "المقررات المسجلة");
    assert_eq!(c.summary[0].value, "6");
    assert_eq!(c.courses.len(), 6);

    let first = &c.courses[0];
    assert_eq!(first.key, "101102");
    assert_eq!(first.code, "ع26101");
    assert_eq!(first.name, "أسس رياضة");
    assert_eq!(first.units, Some(2));
    assert_eq!(first.units_text, "2 وحدات");
    assert_eq!(first.theory_group.as_deref(), Some("2"));
    assert_eq!(first.practical_group, None);

    assert_eq!(first.attendance_stats.len(), 2);
    let theory = &first.attendance_stats[0];
    assert_eq!(theory.label, "غياب النظري");
    assert_eq!(theory.percent_text, "28.57%");
    assert_eq!(theory.percent, Some(28.57));
    assert_eq!(theory.registered_hours, Some(28));
    assert_eq!(theory.present, Some(20));
    assert_eq!(theory.absent, Some(8));
    assert_eq!(theory.unrecorded, Some(0));

    let practical = &first.attendance_stats[1];
    assert_eq!(practical.label, "غياب العملي");
    assert_eq!(practical.percent, None);
    assert_eq!(practical.registered_hours, Some(0));

    assert_eq!(first.lectures.len(), 14);
    let l1 = &first.lectures[0];
    assert_eq!(l1.index, 1);
    assert_eq!(l1.title, "الكسور العادية والعمليات عليها");
    assert_eq!(l1.date, "2026-10-01");
    assert_eq!(l1.kind, "نظري");
    assert_eq!(l1.hours, Some(2.0));
    assert_eq!(l1.notes, "");
    assert_eq!(l1.attendance_text, "حاضر");
    assert_eq!(l1.attendance, AttendanceStatus::Present);
    assert_eq!(first.lectures[3].attendance, AttendanceStatus::Absent);
    assert_eq!(first.lectures[3].attendance_text, "غائب");

    assert_eq!(first.coursework.len(), 3);
    assert_eq!(first.coursework[0].title, "امتحان جزئي أول");
    assert_eq!(first.coursework[0].kind, "نظري");
    assert_eq!(first.coursework[0].max_score, Some(15.0));
    assert_eq!(first.coursework[0].earned_score, Some(7.0));
    assert_eq!(first.coursework[1].earned_score, Some(9.0));
    assert_eq!(first.coursework[2].title, "حضور ومشاركة");
    assert_eq!(first.coursework[2].max_score, Some(10.0));

    let total = first.coursework_total.as_ref().expect("coursework total");
    assert_eq!(total.max_score, Some(40.0));
    assert_eq!(total.earned_score, Some(26.0));

    // Totals across the page (matches the live portal at capture time).
    let lecture_count: usize = c.courses.iter().map(|x| x.lectures.len()).sum();
    let coursework_count: usize = c.courses.iter().map(|x| x.coursework.len()).sum();
    let units: u32 = c.courses.iter().filter_map(|x| x.units).sum();
    assert_eq!(lecture_count, 115);
    assert_eq!(coursework_count, 25);
    assert_eq!(units, 16);

    // Every course has the expected metadata.
    for course in &c.courses {
        assert!(!course.key.is_empty());
        assert!(!course.code.is_empty());
        assert!(!course.name.is_empty());
        assert!(course.units.is_some());
        assert!(course.coursework_total.is_some());
    }
}

#[test]
fn transcript_parses_summary_terms_and_zero_grade_note() {
    let t = parse_transcript(TRANSCRIPT).expect("transcript parses");

    assert_eq!(t.student_name, "طالب تجريبي");
    assert_eq!(t.student_id, "999999999");
    assert_eq!(t.major, "القسم العام");

    assert_eq!(t.summary.pairs.len(), 5);
    assert_eq!(t.summary.registered_courses, Some(0.0));
    assert_eq!(t.summary.completed_courses, Some(0.0));
    assert_eq!(t.summary.registered_units, Some(0.0));
    assert_eq!(t.summary.completed_units, Some(0.0));
    assert_eq!(t.summary.final_gpa, None);
    assert_eq!(t.summary.final_gpa_text, "—");

    assert_eq!(t.terms.len(), 1);
    let term = &t.terms[0];
    assert_eq!(term.name, "خريف 2027/26");
    assert!(term
        .note
        .as_deref()
        .unwrap_or_default()
        .contains("جميع درجاته صفر"));
    assert_eq!(term.courses.len(), 6);
    let first = &term.courses[0];
    assert_eq!(first.index, 1);
    assert_eq!(first.code, "ع26101");
    assert_eq!(first.name, "أسس رياضة");
    assert_eq!(first.units, Some(2.0));
    assert_eq!(first.grade, "0");
    assert_eq!(first.grade_value, Some(0.0));
    assert_eq!(first.points, Some(0.0));
}

#[test]
fn plan_empty_and_populated() {
    let p = parse_plan(PLAN).expect("plan parses");
    assert_eq!(p.stats.len(), 4);
    assert_eq!(p.stats[0].label, "إجمالي المقررات المطلوبة");
    assert_eq!(p.stats[0].value, "0");
    assert_eq!(p.completion_text, "نسبة إنجاز الخطة الدراسية: 0%");
    assert_eq!(p.completion_percent, Some(0.0));
    assert_eq!(p.remaining_text, "المقررات المتبقية: 0");
    assert_eq!(p.identity.len(), 3);
    assert!(p.empty);
    assert!(p.items.is_empty());
    assert_eq!(
        p.empty_message.as_deref(),
        Some("لا توجد مقررات في هذا العرض")
    );

    let p2 = parse_plan(PLAN_ITEMS).expect("populated plan parses");
    assert!(!p2.empty);
    assert_eq!(p2.completion_percent, Some(33.33));
    assert_eq!(p2.items.len(), 3);
    assert_eq!(p2.items[0].state.as_deref(), Some("done"));
    assert_eq!(p2.items[0].completion, "منجز");
    assert_eq!(p2.items[1].state.as_deref(), Some("open"));
    assert_eq!(p2.items[1].links.len(), 1);
    assert_eq!(p2.items[1].links[0].href, "download.php?id=101103");
    assert_eq!(p2.items[1].links[0].text, "تحميل المقرر");
    assert_eq!(p2.items[2].state.as_deref(), Some("pending"));
}

#[test]
fn contact_empty_and_with_messages() {
    let c = parse_contact(CONTACT).expect("contact parses");
    assert_eq!(c.message_count, Some(0));
    assert_eq!(c.student_name.as_deref(), Some("طالب تجريبي"));
    assert_eq!(c.student_id.as_deref(), Some("999999999"));
    assert_eq!(c.department.as_deref(), Some("القسم العام"));
    assert!(c.messages.is_empty());

    let c2 = parse_contact(CONTACT_MESSAGES).expect("messages contact parses");
    assert_eq!(c2.message_count, Some(2));
    assert_eq!(c2.messages.len(), 2);
    assert_eq!(c2.messages[0].from, "student");
    assert_eq!(c2.messages[0].author.as_deref(), Some("طالب تجريبي"));
    assert_eq!(
        c2.messages[0].body,
        "السلام عليكم، أريد التأكد من موعد تسليم المشروع."
    );
    assert_eq!(c2.messages[0].meta, vec!["2026-12-20 10:15".to_string()]);
    assert_eq!(c2.messages[1].from, "admin");
    assert_eq!(c2.messages[1].author.as_deref(), Some("إدارة التسجيل"));
    assert!(c2.messages[1].body.contains("موعد التسليم يوم الخميس"));
}

#[test]
fn generic_page_extracts_title_and_excerpt() {
    let g = parse_generic_page(RESULT);
    assert_eq!(g.title, "نتيجة الفصل — خريف 2027/26");
    assert!(g.excerpt.contains("أسس رياضة"));
    assert!(g.excerpt.len() <= 1800);
}

#[test]
fn section_keys_round_trip() {
    for s in Section::ALL {
        assert_eq!(Section::from_key(s.key()), Some(s));
    }
    assert_eq!(Section::from_key("nope"), None);
}
