use supra_core::Iqd;

/// Converts an IQD integer amount into formal Arabic words (التفقيط) for payslips and vouchers.
pub fn tafqeet_ar(amount: Iqd) -> String {
    let val = amount.amount();
    if val == 0 {
        return "صفر دينار عراقي فقط لا غير".to_string();
    }
    let neg = val < 0;
    let words = number_to_ar(val.unsigned_abs());
    if neg {
        format!("سالب {words} دينار عراقي فقط لا غير")
    } else {
        format!("{words} دينار عراقي فقط لا غير")
    }
}

/// Converts an IQD integer amount into formal English words for bilingual payslips.
pub fn tafqeet_en(amount: Iqd) -> String {
    let val = amount.amount();
    if val == 0 {
        return "Zero Iraqi Dinars Only".to_string();
    }
    let neg = val < 0;
    let words = number_to_en(val.unsigned_abs());
    let unit = if val.unsigned_abs() == 1 {
        "Iraqi Dinar"
    } else {
        "Iraqi Dinars"
    };
    if neg {
        format!("Minus {words} {unit} Only")
    } else {
        format!("{words} {unit} Only")
    }
}

fn number_to_ar(n: u64) -> String {
    if n == 0 {
        return "صفر".to_string();
    }

    let scales: &[(u64, &str, &str, &str)] = &[
        (1_000_000_000, "مليار", "ملياران", "مليارات"),
        (1_000_000, "مليون", "مليونان", "ملايين"),
        (1_000, "ألف", "ألفان", "آلاف"),
    ];

    let mut rem = n;
    let mut parts = Vec::new();

    for &(divisor, singular, dual, plural) in scales {
        if rem >= divisor {
            let chunk = rem / divisor;
            rem %= divisor;
            let text = match chunk {
                1 => singular.to_string(),
                2 => dual.to_string(),
                3..=10 => format!("{} {}", under_1000_ar(chunk), plural),
                _ => format!("{} {}", under_1000_ar(chunk), singular),
            };
            parts.push(text);
        }
    }

    if rem > 0 {
        parts.push(under_1000_ar(rem));
    }

    parts.join(" و")
}

fn under_1000_ar(n: u64) -> String {
    const ONES: [&str; 20] = [
        "",
        "واحد",
        "اثنان",
        "ثلاثة",
        "أربعة",
        "خمسة",
        "ستة",
        "سبعة",
        "ثمانية",
        "تسعة",
        "عشرة",
        "أحد عشر",
        "اثنا عشر",
        "ثلاثة عشر",
        "أربعة عشر",
        "خمسة عشر",
        "ستة عشر",
        "سبعة عشر",
        "ثمانية عشر",
        "تسعة عشر",
    ];
    const TENS: [&str; 10] = [
        "",
        "",
        "عشرون",
        "ثلاثون",
        "أربعون",
        "خمسون",
        "ستون",
        "سبعون",
        "ثمانون",
        "تسعون",
    ];
    const HUNDREDS: [&str; 10] = [
        "",
        "مائة",
        "مئتان",
        "ثلاثمائة",
        "أربعمائة",
        "خمسمائة",
        "ستمائة",
        "سبعمائة",
        "ثمانمائة",
        "تسعمائة",
    ];

    let mut parts = Vec::new();
    let h = (n / 100) as usize;
    let rest = n % 100;

    if h > 0 {
        parts.push(HUNDREDS[h].to_string());
    }

    if rest > 0 {
        if rest < 20 {
            parts.push(ONES[rest as usize].to_string());
        } else {
            let u = (rest % 10) as usize;
            let t = (rest / 10) as usize;
            if u > 0 {
                parts.push(format!("{} و{}", ONES[u], TENS[t]));
            } else {
                parts.push(TENS[t].to_string());
            }
        }
    }

    parts.join(" و")
}

fn number_to_en(n: u64) -> String {
    if n == 0 {
        return "Zero".to_string();
    }

    let scales = [
        (1_000_000_000_u64, "Billion"),
        (1_000_000_u64, "Million"),
        (1_000_u64, "Thousand"),
    ];

    let mut rem = n;
    let mut parts = Vec::new();

    for (divisor, label) in scales {
        if rem >= divisor {
            let chunk = rem / divisor;
            rem %= divisor;
            parts.push(format!("{} {}", under_1000_en(chunk), label));
        }
    }

    if rem > 0 {
        parts.push(under_1000_en(rem));
    }

    parts.join(" ")
}

fn under_1000_en(n: u64) -> String {
    const ONES: [&str; 20] = [
        "",
        "One",
        "Two",
        "Three",
        "Four",
        "Five",
        "Six",
        "Seven",
        "Eight",
        "Nine",
        "Ten",
        "Eleven",
        "Twelve",
        "Thirteen",
        "Fourteen",
        "Fifteen",
        "Sixteen",
        "Seventeen",
        "Eighteen",
        "Nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
    ];

    let mut parts = Vec::new();
    let h = n / 100;
    let rest = n % 100;

    if h > 0 {
        parts.push(format!("{} Hundred", ONES[h as usize]));
    }
    if rest > 0 {
        if rest < 20 {
            parts.push(ONES[rest as usize].to_string());
        } else {
            let t = rest / 10;
            let u = rest % 10;
            if u > 0 {
                parts.push(format!("{}-{}", TENS[t as usize], ONES[u as usize]));
            } else {
                parts.push(TENS[t as usize].to_string());
            }
        }
    }

    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tafqeet_covers_key_iqd_amounts() {
        assert_eq!(tafqeet_ar(Iqd(0)), "صفر دينار عراقي فقط لا غير");
        assert_eq!(tafqeet_en(Iqd(0)), "Zero Iraqi Dinars Only");
        assert_eq!(
            tafqeet_en(Iqd(1_250_000)),
            "One Million Two Hundred Fifty Thousand Iraqi Dinars Only"
        );
        assert_eq!(
            tafqeet_ar(Iqd(1_250_000)),
            "مليون ومئتان وخمسون ألف دينار عراقي فقط لا غير"
        );
    }
}
