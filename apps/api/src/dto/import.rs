use serde::Deserialize;

/// One line of the file, as typed. Everything is text until it is checked.
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Row {
    pub line: i32,
    pub student_number: String,
    pub lrn: String,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: String,
    pub suffix: String,
    pub sex: String,
    pub birthdate: String,
    pub address: String,
    pub student_email: String,
    pub grade_level: String,
    pub section: String,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_email: String,
    pub guardian_phone: String,
    pub paid: String,
}

#[derive(Deserialize)]
pub struct Import {
    pub school_year_id: i64,
    pub rows: Vec<Row>,
    /// False only checks the rows.
    pub save: bool,
    /// The school has each family's consent to keep these records.
    #[serde(default)]
    pub consent: bool,
}
