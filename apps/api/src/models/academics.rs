use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

/// A class (subject taught to a section) with what grading needs to know.
#[derive(sqlx::FromRow, Serialize)]
pub struct Class {
    pub offering_id: i64,
    pub school_year_id: i64,
    pub school_year: String,
    /// How many grading periods the school year has.
    pub periods: i16,
    pub section_id: i64,
    pub section: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub subject_code: String,
    pub subject_name: String,
    pub grading_group: String,
    pub semester: Option<i16>,
    pub teacher_id: Option<i64>,
    pub teacher: Option<String>,
    pub adviser_id: Option<i64>,
    /// The initial grade, in hundredths, that becomes a 75 under the school year's rules.
    pub passing_initial: i32,
    #[serde(skip)]
    pub weight_ww: i32,
    #[serde(skip)]
    pub weight_pt: i32,
    #[serde(skip)]
    pub weight_qa: i32,
}

impl Class {
    /// Percent weights of Written Works, Performance Tasks and Quarterly Assessment.
    pub fn weights(&self) -> [i64; 3] {
        [self.weight_ww, self.weight_pt, self.weight_qa].map(i64::from)
    }
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Sheet {
    pub id: i64,
    pub ww_max: i32,
    pub pt_max: i32,
    pub qa_max: i32,
    pub status: String,
    pub returned_reason: String,
    pub submitted_at: Option<DateTime<Utc>>,
    pub locked_at: Option<DateTime<Utc>>,
    pub released_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct SheetRow {
    pub enrollment_id: i64,
    pub student_number: Option<String>,
    pub name: String,
    pub sex: String,
    pub ww: Option<i32>,
    pub pt: Option<i32>,
    pub qa: Option<i32>,
    /// Hundredths: 8325 is 83.25.
    pub initial_grade: Option<i32>,
    pub grade: Option<i16>,
    /// Submitted in the section the learner moved from, when there is no grade here.
    pub carried_grade: Option<i16>,
    pub carried_from: Option<String>,
}

#[derive(Serialize)]
pub struct SheetView {
    pub class: Class,
    pub quarter: i16,
    /// The grading periods of this class: all of them, or its part of the year.
    pub quarters: Vec<i16>,
    /// Percent weights of Written Works, Performance Tasks and Quarterly Assessment.
    pub weights: [i64; 3],
    pub sheet: Option<Sheet>,
    pub can_edit: bool,
    pub can_manage: bool,
    pub rows: Vec<SheetRow>,
    /// The activities behind the written works and performance tasks, if the teacher uses them.
    pub activities: Vec<crate::dto::academics::Activity>,
}

/// The Registrar's list: one row per class and quarter.
#[derive(sqlx::FromRow, Serialize)]
pub struct SheetSummary {
    pub offering_id: i64,
    pub section: String,
    pub grade_level: String,
    pub subject_code: String,
    pub subject_name: String,
    pub teacher: Option<String>,
    pub semester: Option<i16>,
    pub status: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub students: i64,
    pub graded: i64,
}

#[derive(Serialize)]
pub struct MyClass {
    pub offering_id: i64,
    pub subject_code: String,
    pub subject_name: String,
    pub section_id: i64,
    pub section: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub semester: Option<i16>,
    pub students: i64,
    /// Quarter and status, for the quarters the class is graded in.
    pub sheets: Vec<(i16, String)>,
}

#[derive(sqlx::FromRow)]
pub struct MyClassRow {
    pub offering_id: i64,
    pub subject_code: String,
    pub subject_name: String,
    pub section_id: i64,
    pub section: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub semester: Option<i16>,
    pub students: i64,
    pub statuses: Vec<String>,
    pub quarters: Vec<i16>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Advisory {
    pub section_id: i64,
    pub section: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub students: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct SectionInfo {
    pub id: i64,
    pub name: String,
    pub grade_level: String,
    pub school_year: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub adviser_id: Option<i64>,
    pub adviser: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct AttendanceRow {
    pub enrollment_id: i64,
    pub student_number: Option<String>,
    pub lrn: Option<String>,
    pub name: String,
    pub sex: String,
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct AttendanceDay {
    pub section: SectionInfo,
    /// The subject, when this is the attendance of one class and not the adviser's daily record.
    pub subject: Option<String>,
    pub teacher: Option<String>,
    pub day: NaiveDate,
    pub can_edit: bool,
    pub rows: Vec<AttendanceRow>,
    /// With the daily record, what the subject teachers marked that day.
    pub class_marks: Vec<ClassMark>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ClassMark {
    pub offering_id: i64,
    pub enrollment_id: i64,
    pub subject_name: String,
    pub status: String,
}

#[derive(Serialize)]
pub struct ImportProblem {
    pub line: i32,
    pub value: String,
    pub reason: String,
}

#[derive(Serialize)]
pub struct Imported {
    pub imported: usize,
    pub problems: Vec<ImportProblem>,
}

// Report card (DepEd SF9)

#[derive(sqlx::FromRow, Serialize)]
pub struct Learner {
    pub enrollment_id: i64,
    pub name: String,
    pub lrn: Option<String>,
    pub student_number: Option<String>,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub strand: Option<String>,
    pub section_id: Option<i64>,
    pub section: Option<String>,
    pub adviser_id: Option<i64>,
    pub adviser: Option<String>,
    pub school_year: String,
    pub periods: i16,
    pub status: String,
}

#[derive(sqlx::FromRow)]
pub struct GradeRow {
    pub offering_id: i64,
    pub subject_id: i64,
    /// The whole subject when this one is a part: its id, code and name.
    pub whole_id: Option<i64>,
    pub whole_code: Option<String>,
    pub whole_name: Option<String>,
    pub subject_code: String,
    pub subject_name: String,
    pub semester: Option<i16>,
    pub quarter: Option<i16>,
    pub grade: Option<i16>,
}

#[derive(Serialize)]
pub struct SubjectGrades {
    pub subject_code: String,
    pub subject_name: String,
    pub semester: Option<i16>,
    /// Indexed by quarter 1 to 4.
    pub quarters: [Option<i16>; 4],
    pub final_grade: Option<i16>,
    /// A part of the subject above it, such as Music under MAPEH; not in the general average.
    pub part: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct AttendanceMonth {
    pub month: String,
    pub school_days: i64,
    pub present: i64,
    pub absent: i64,
    pub late: i64,
}

#[derive(Serialize)]
pub struct ReportCard {
    pub learner: Learner,
    pub subjects: Vec<SubjectGrades>,
    /// One for Kinder to Grade 10; one per semester for Senior High.
    pub general_averages: Vec<(Option<i16>, Option<i16>)>,
    pub attendance: Vec<AttendanceMonth>,
    /// Nursery and Kinder only, in place of grades.
    pub checklist: Option<super::checklist::CardChecklist>,
    /// Families see released quarters only; staff also see locked ones.
    pub released_only: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct RecordStudent {
    pub id: i64,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: String,
    pub suffix: String,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub lrn: Option<String>,
    pub student_number: Option<String>,
    pub address: String,
    /// The school named on the first application.
    pub previous_school: String,
    pub first_enrolled: Option<String>,
}

#[derive(Serialize)]
pub struct Records {
    pub student: RecordStudent,
    pub school: super::RecordSettings,
    /// One report card for each school year here, the earliest first.
    pub years: Vec<ReportCard>,
    /// School years from before this system, typed in by the Registrar.
    pub prior: Vec<super::prior::PriorRecord>,
}
