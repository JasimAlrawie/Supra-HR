//! Deterministic amount-in-words (tafqeet) for payslips and vouchers.

use crate::Lang;

const EN_ONES: [&str; 20] = [
    "", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen",
    "eighteen", "nineteen",
];
const EN_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const EN_SCALES: [&str; 5] = ["", "thousand", "million", "billion", "trillion"];

fn en_group(n: i64) -> String {
    let mut parts = Vec::new();
    if n >= 100 {
        parts.push(format!("{} hundred", EN_ONES[(n / 100) as usize]));
    }
    let rest = n % 100;
    if rest >= 20 {
        let ten = EN_TENS[(rest / 10) as usize];
        if rest % 10 == 0 {
            parts.push(ten.to_string());
        } else {
            parts.push(format!("{}-{}", ten, EN_ONES[(rest % 10) as usize]));
        }
    } else if rest > 0 {
        parts.push(EN_ONES[rest as usize].to_string());
    }
    parts.join(" ")
}

pub fn tafqeet_en(amount: i64) -> String {
    if amount == 0 {
        return "zero".to_string();
    }
    if amount < 0 {
        return format!("minus {}", tafqeet_en(-amount));
    }
    let mut groups = Vec::new();
    let mut n = amount;
    let mut scale = 0;
    while n > 0 {
        let group = n % 1000;
        if group > 0 {
            let words = en_group(group);
            if EN_SCALES[scale].is_empty() {
                groups.push(words);
            } else {
                groups.push(format!("{} {}", words, EN_SCALES[scale]));
            }
        }
        n /= 1000;
        scale += 1;
    }
    groups.reverse();
    groups.join(" ")
}

const AR_ONES: [&str; 20] = [
    "", "واحد", "اثنان", "ثلاثة", "أربعة", "خمسة", "ستة", "سبعة", "ثمانية", "تسعة", "عشرة",
    "أحد عشر", "اثنا عشر", "ثلاثة عشر", "أربعة عشر", "خمسة عشر", "ستة عشر", "سبعة عشر",
    "ثمانية عشر", "تسعة عشر",
];
const AR_TENS: [&str; 10] = [
    "", "", "عشرون", "ثلاثون", "أربعون", "خمسون", "ستون", "سبعون", "ثمانون", "تسعون",
];
const AR_HUNDREDS: [&str; 10] = [
    "", "مئة", "مئتان", "ثلاثمئة", "أربعمئة", "خمسمئة", "ستمئة", "سبعمئة", "ثمانمئة", "تسعمئة",
];
// (singular, dual, plural 3-10, accusative 11-99)
const AR_SCALES: [(&str, &str, &str, &str); 5] = [
    ("", "", "", ""),
    ("ألف", "ألفان", "آلاف", "ألفاً"),
    ("مليون", "مليونان", "ملايين", "مليوناً"),
    ("مليار", "ملياران", "مليارات", "ملياراً"),
    ("تريليون", "تريليونان", "تريليونات", "تريليوناً"),
];

fn ar_group(n: i64) -> String {
    let mut parts = Vec::new();
    if n >= 100 {
        parts.push(AR_HUNDREDS[(n / 100) as usize].to_string());
    }
    let rest = n % 100;
    if rest >= 20 {
        if rest % 10 == 0 {
            parts.push(AR_TENS[(rest / 10) as usize].to_string());
        } else {
            parts.push(format!(
                "{} و{}",
                AR_ONES[(rest % 10) as usize],
                AR_TENS[(rest / 10) as usize]
            ));
        }
    } else if rest > 0 {
        parts.push(AR_ONES[rest as usize].to_string());
    }
    parts.join(" و")
}

pub fn tafqeet_ar(amount: i64) -> String {
    if amount == 0 {
        return "صفر".to_string();
    }
    if amount < 0 {
        return format!("سالب {}", tafqeet_ar(-amount));
    }
    let mut groups = Vec::new();
    let mut n = amount;
    let mut scale = 0usize;
    while n > 0 {
        let group = n % 1000;
        if group > 0 {
            if scale == 0 {
                groups.push(ar_group(group));
            } else {
                let (singular, dual, plural, accusative) = AR_SCALES[scale];
                let text = match group {
                    1 => singular.to_string(),
                    2 => dual.to_string(),
                    3..=10 => format!("{} {}", ar_group(group), plural),
                    11..=99 => format!("{} {}", ar_group(group), accusative),
                    _ => format!("{} {}", ar_group(group), singular),
                };
                groups.push(text);
            }
        }
        n /= 1000;
        scale += 1;
    }
    groups.reverse();
    groups.join(" و")
}

pub fn tafqeet(lang: Lang, amount: i64) -> String {
    match lang {
        Lang::Ar => tafqeet_ar(amount),
        Lang::En => tafqeet_en(amount),
    }
}

/// Full voucher phrasing, e.g. "مليون ومئتان وخمسون ألفاً دينار عراقي فقط لا غير".
pub fn tafqeet_iqd(lang: Lang, amount: i64) -> String {
    match lang {
        Lang::Ar => format!("{} دينار عراقي فقط لا غير", tafqeet_ar(amount)),
        Lang::En => format!("{} Iraqi dinars only", tafqeet_en(amount)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_values() {
        assert_eq!(tafqeet_en(0), "zero");
        assert_eq!(tafqeet_en(250), "two hundred fifty");
        assert_eq!(tafqeet_en(1_000), "one thousand");
        assert_eq!(tafqeet_en(12_500), "twelve thousand five hundred");
        assert_eq!(tafqeet_en(1_250_000), "one million two hundred fifty thousand");
        assert_eq!(tafqeet_en(100_000_000), "one hundred million");
    }
    #[test]
    fn arabic_values() {
        assert_eq!(tafqeet_ar(0), "صفر");
        assert_eq!(tafqeet_ar(250), "مئتان وخمسون");
        assert_eq!(tafqeet_ar(1_000), "ألف");
        assert_eq!(tafqeet_ar(2_000), "ألفان");
        assert_eq!(tafqeet_ar(12_500), "اثنا عشر ألفاً وخمسمئة");
        assert_eq!(tafqeet_ar(1_250_000), "مليون ومئتان وخمسون ألفاً");
        assert_eq!(tafqeet_ar(100_000_000), "مئة مليون");
        assert!(tafqeet_iqd(Lang::Ar, 1_250_000).ends_with("دينار عراقي فقط لا غير"));
    }
}
