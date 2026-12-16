use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GameDate {
    pub year: i64,
    pub month: u8,
    pub day: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalendarError {
    InvalidMonth,
    InvalidDay,
}

impl GameDate {
    pub fn new(year: i64, month: u8, day: u8) -> Result<Self, CalendarError> {
        if !(1..=12).contains(&month) {
            return Err(CalendarError::InvalidMonth);
        }

        let max_day = Self::days_in_month(year, month);

        if day == 0 || day > max_day {
            return Err(CalendarError::InvalidDay);
        }

        Ok(Self { year, month, day })
    }

    pub fn is_leap_year(year: i64) -> bool {
        year.rem_euclid(400) == 0
            || (year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0)
    }

    pub fn days_in_month(year: i64, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if Self::is_leap_year(year) => 29,
            2 => 28,
            _ => 0,
        }
    }

    pub fn next_day(&mut self) {
        let max_day = Self::days_in_month(self.year, self.month);

        if self.day < max_day {
            self.day += 1;
            return;
        }

        self.day = 1;

        if self.month < 12 {
            self.month += 1;
        } else {
            self.month = 1;
            self.year += 1;
        }
    }

    pub fn previous_day(&mut self) {
        if self.day > 1 {
            self.day -= 1;
            return;
        }

        if self.month > 1 {
            self.month -= 1;
        } else {
            self.month = 12;
            self.year -= 1;
        }

        self.day = Self::days_in_month(self.year, self.month);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_year_is_correct() {
        assert!(GameDate::is_leap_year(2000));
        assert!(!GameDate::is_leap_year(1900));
        assert!(GameDate::is_leap_year(2024));
        assert!(!GameDate::is_leap_year(2025));
    }

    #[test]
    fn february_has_29_days_in_leap_year() {
        assert_eq!(GameDate::days_in_month(2024, 2), 29);
    }

    #[test]
    fn date_moves_to_next_month() {
        let mut date = GameDate::new(2026, 1, 31).unwrap();
        date.next_day();
        assert_eq!(date, GameDate::new(2026, 2, 1).unwrap());
    }

    #[test]
    fn date_moves_to_next_year() {
        let mut date = GameDate::new(2026, 12, 31).unwrap();
        date.next_day();
        assert_eq!(date, GameDate::new(2027, 1, 1).unwrap());
    }

    #[test]
    fn date_moves_back_across_year_zero() {
        let mut date = GameDate::new(1, 1, 1).unwrap();
        date.previous_day();
        assert_eq!(date, GameDate::new(0, 12, 31).unwrap());
    }

    #[test]
    fn invalid_date_is_rejected() {
        assert_eq!(GameDate::new(2026, 2, 30), Err(CalendarError::InvalidDay));
    }

    #[test]
    fn date_round_trips_through_serde() {
        let date = GameDate::new(2026, 12, 17).unwrap();
        let json = serde_json::to_string(&date).unwrap();
        let decoded: GameDate = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, date);
    }
}
