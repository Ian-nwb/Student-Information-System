pub mod academics;
pub mod audit;
pub mod billing;
pub mod checklist;
pub mod documents;
pub mod enrollment;
pub mod evaluation;
pub mod hr;
pub mod import;
pub mod leave;
pub mod library;
pub mod lms;
pub mod notifications;
pub mod payroll;
pub mod prior;
pub mod reports;
pub mod settings;
pub mod setup;
pub mod site;
pub mod tickets;
pub mod users;

/// The ORDER BY of a list split into pages. `sort` names a column, with "-" in front for
/// the other way; only the names in `allowed` count, so what a user sends never becomes SQL.
/// Each column can be several expressions, separated by semicolons. `then` keeps the order stable.
pub fn order_by(sort: &str, allowed: &[(&str, &str)], default: &str, then: &str) -> String {
    let (key, down) = sort.strip_prefix('-').map_or((sort, false), |k| (k, true));
    match allowed.iter().find(|(k, _)| *k == key) {
        Some((_, columns)) => {
            let way = if down { "DESC" } else { "ASC" };
            let columns: Vec<String> = columns
                .split(';')
                .map(|c| format!("{} {way} NULLS LAST", c.trim()))
                .collect();
            format!("{}, {then}", columns.join(", "))
        }
        None => default.to_string(),
    }
}
