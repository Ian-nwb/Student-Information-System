//! CSV files for spreadsheets.

/// Quotes fields that need it. Text that a spreadsheet would run as a formula
/// gets a leading apostrophe, because names and notes are typed by users.
fn field(value: &str) -> String {
    let formula =
        value.starts_with(['=', '+', '-', '@', '\t', '\r']) && value.parse::<f64>().is_err();
    let value = if formula {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if value.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

/// Starts with a byte order mark so Excel reads accented names correctly.
pub fn file(header: &[&str], rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut out = String::from("\u{feff}");
    let mut line = |cells: Vec<String>| {
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    };
    line(header.iter().map(|h| field(h)).collect());
    for row in rows {
        line(row.iter().map(|c| field(c)).collect());
    }
    out
}

/// 1250050 as "12500.50", which spreadsheets read as a number.
pub fn amount(centavos: i64) -> String {
    let sign = if centavos < 0 { "-" } else { "" };
    let c = centavos.abs();
    format!("{sign}{}.{:02}", c / 100, c % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_fields() {
        let rows = vec![vec![
            "Peña, Ana \"Nene\"".into(),
            "=HYPERLINK(1)".into(),
            amount(-5),
        ]];
        assert_eq!(
            file(&["Name", "Note", "Amount"], rows),
            "\u{feff}Name,Note,Amount\r\n\"Peña, Ana \"\"Nene\"\"\",'=HYPERLINK(1),-0.05\r\n"
        );
        assert_eq!(amount(1_250_050), "12500.50");
    }
}
