//! Domain models parsed from the CIT portal pages.
//!
//! All models serialize to camelCase JSON, which is what the desktop UI and
//! the AI tools consume. Each model has a schema version tracked in the
//! `snapshots` table so the storage layer can evolve safely.

pub mod announcements;
pub mod common;
pub mod contact;
pub mod courses;
pub mod dashboard;
pub mod exams;
pub mod plan;
pub mod timetable;
pub mod transcript;

pub use announcements::*;
pub use common::*;
pub use contact::*;
pub use courses::*;
pub use dashboard::*;
pub use exams::*;
pub use plan::*;
pub use timetable::*;
pub use transcript::*;

/// Sections of the portal that are synced and cached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Dashboard,
    Timetable,
    Exams,
    Courses,
    Transcript,
    Plan,
    Contact,
    Result,
}

impl Section {
    /// Order used during a full sync.
    pub const ALL: [Section; 8] = [
        Section::Dashboard,
        Section::Timetable,
        Section::Exams,
        Section::Courses,
        Section::Transcript,
        Section::Plan,
        Section::Contact,
        Section::Result,
    ];

    /// Stable key used in SQLite, events and the frontend.
    pub fn key(self) -> &'static str {
        match self {
            Section::Dashboard => "dashboard",
            Section::Timetable => "timetable",
            Section::Exams => "exams",
            Section::Courses => "courses",
            Section::Transcript => "transcript",
            Section::Plan => "plan",
            Section::Contact => "contact",
            Section::Result => "result",
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.key() == key)
    }

    pub fn title_ar(self) -> &'static str {
        match self {
            Section::Dashboard => "الرئيسية",
            Section::Timetable => "جدول المحاضرات",
            Section::Exams => "جدول الامتحانات النهائية",
            Section::Courses => "مقررات الفصل",
            Section::Transcript => "كشف الدرجات",
            Section::Plan => "المقررات المطلوبة",
            Section::Contact => "التواصل",
            Section::Result => "نتيجة الفصل",
        }
    }

    pub fn schema_version(self) -> u32 {
        1
    }
}
