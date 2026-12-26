use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Shift {
    pub start_minute: i64, // minutes from midnight, 480 = 08:00
    pub end_minute: i64,   // 960 = 16:00
    pub grace_minutes: i64,
    pub break_minutes: i64,
    pub is_overnight: bool,
}

impl Default for Shift {
    fn default() -> Self {
        Self { start_minute: 480, end_minute: 960, grace_minutes: 15, break_minutes: 0, is_overnight: false }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttendanceCalc {
    pub worked_minutes: i64,
    pub late_minutes: i64,
    pub early_leave_minutes: i64,
    pub overtime_minutes: i64,
    pub status: String, // present | late | absent
}

pub fn parse_hhmm(text: &str) -> Option<i64> {
    let (h, m) = text.trim().split_once(':')?;
    let h: i64 = h.trim().parse().ok()?;
    let m: i64 = m.trim().get(..2)?.parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

pub fn format_hhmm(minute: i64) -> String {
    let m = minute.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

pub fn compute(shift: &Shift, check_in: Option<i64>, check_out: Option<i64>) -> AttendanceCalc {
    let (Some(cin), Some(cout_raw)) = (check_in, check_out) else {
        return AttendanceCalc {
            worked_minutes: 0,
            late_minutes: 0,
            early_leave_minutes: 0,
            overtime_minutes: 0,
            status: "absent".to_string(),
        };
    };
    let mut end = shift.end_minute;
    if shift.is_overnight && end <= shift.start_minute {
        end += 1440;
    }
    let mut cout = cout_raw;
    if shift.is_overnight && cout <= cin {
        cout += 1440;
    }
    let worked = (cout - cin - shift.break_minutes).max(0);
    let late = (cin - shift.start_minute - shift.grace_minutes).max(0);
    let early = (end - cout).max(0);
    let overtime = (cout - end).max(0);
    AttendanceCalc {
        worked_minutes: worked,
        late_minutes: late,
        early_leave_minutes: early,
        overtime_minutes: overtime,
        status: if late > 0 { "late".to_string() } else { "present".to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_and_overtime() {
        let shift = Shift::default();
        let c = compute(&shift, parse_hhmm("08:30"), parse_hhmm("17:00"));
        assert_eq!(c.late_minutes, 15); // 30 min late minus 15 grace
        assert_eq!(c.overtime_minutes, 60);
        assert_eq!(c.status, "late");
    }
    #[test]
    fn overnight_shift() {
        let shift = Shift { start_minute: 1320, end_minute: 360, grace_minutes: 10, break_minutes: 30, is_overnight: true };
        let c = compute(&shift, parse_hhmm("22:00"), parse_hhmm("06:30"));
        assert_eq!(c.worked_minutes, 480);
        assert_eq!(c.overtime_minutes, 30);
    }
    #[test]
    fn absent_when_no_punch() {
        assert_eq!(compute(&Shift::default(), None, None).status, "absent");
    }
}
