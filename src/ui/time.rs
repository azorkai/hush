use chrono::{DateTime, Datelike, FixedOffset, TimeZone, Utc};

/// Wall clock used for formatting. Tests and snapshots pin it so output is stable.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub offset: FixedOffset,
    /// Fixed "now" in ms since the epoch, or `None` for the real time.
    pub now: Option<u64>,
}

impl Clock {
    pub fn local() -> Self {
        Clock {
            offset: *chrono::Local::now().offset(),
            now: None,
        }
    }

    pub fn fixed(now: u64) -> Self {
        Clock {
            offset: FixedOffset::east_opt(0).expect("zero offset"),
            now: Some(now),
        }
    }

    fn at(&self, ms: u64) -> DateTime<FixedOffset> {
        Utc.timestamp_millis_opt(ms as i64)
            .single()
            .unwrap_or_default()
            .with_timezone(&self.offset)
    }

    fn now(&self) -> DateTime<FixedOffset> {
        self.at(self.now.unwrap_or_else(crate::model::now_millis))
    }

    /// "14:05" today, "Mon" this week, "28 Nov" this year, "28 Nov 2025" otherwise.
    pub fn short(&self, ms: u64) -> String {
        if ms == 0 {
            return String::new();
        }
        let t = self.at(ms);
        let now = self.now();
        let days = (now.date_naive() - t.date_naive()).num_days();
        if days == 0 {
            t.format("%H:%M").to_string()
        } else if (1..7).contains(&days) {
            t.format("%a").to_string()
        } else if t.year() == now.year() {
            t.format("%-d %b").to_string()
        } else {
            t.format("%-d %b %Y").to_string()
        }
    }

    pub fn time(&self, ms: u64) -> String {
        self.at(ms).format("%H:%M").to_string()
    }

    /// Day separator label in a conversation.
    pub fn day(&self, ms: u64) -> String {
        let t = self.at(ms);
        let days = (self.now().date_naive() - t.date_naive()).num_days();
        match days {
            0 => "Today".into(),
            1 => "Yesterday".into(),
            _ => t.format("%A, %-d %B %Y").to_string(),
        }
    }

    pub fn same_day(&self, a: u64, b: u64) -> bool {
        self.at(a).date_naive() == self.at(b).date_naive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_764_511_200_000; // 2025-11-30 14:00 UTC

    #[test]
    fn short_formats() {
        let c = Clock::fixed(NOW);
        assert_eq!(c.short(NOW - 60_000), "13:59");
        assert_eq!(c.short(NOW - 2 * 86_400_000), "Fri");
        assert_eq!(c.short(NOW - 30 * 86_400_000), "31 Oct");
        assert_eq!(c.short(0), "");
        assert_eq!(c.day(NOW - 86_400_000), "Yesterday");
    }
}
