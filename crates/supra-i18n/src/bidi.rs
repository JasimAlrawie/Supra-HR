use supra_core::{Iqd, Language};

/// Wraps a left-to-right token (codes, dates, formatted amounts) in Unicode BiDi isolates
/// (`LRI ... PDI`) so it displays accurately inside Arabic RTL sentences.
pub fn ltr_isolate(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

/// Converts ASCII Western digits (`0-9`) to Eastern Arabic-Indic digits (`٠-٩`).
pub fn to_eastern_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '0' => '٠',
            '1' => '١',
            '2' => '٢',
            '3' => '٣',
            '4' => '٤',
            '5' => '٥',
            '6' => '٦',
            '7' => '٧',
            '8' => '٨',
            '9' => '٩',
            ',' => '٬',
            '.' => '٫',
            other => other,
        })
        .collect()
}

/// Formats an IQD amount honoring both active language direction and numeral style preference.
pub fn format_iqd(amount: Iqd, lang: Language, eastern_digits: bool) -> String {
    let raw = amount.format_plain();
    let num = if eastern_digits {
        to_eastern_digits(&raw)
    } else {
        raw
    };
    match lang {
        Language::Ar => format!("{} د.ع", ltr_isolate(&num)),
        Language::En => format!("IQD {num}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_eastern_digits_and_formats_iqd() {
        assert_eq!(to_eastern_digits("1,250,000"), "١٬٢٥٠٬٠٠٠");
        assert_eq!(format_iqd(Iqd(500_000), Language::En, false), "IQD 500,000");
        assert!(format_iqd(Iqd(500_000), Language::Ar, false).contains("د.ع"));
    }
}
