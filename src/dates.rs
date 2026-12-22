//! Days as numbers, and rows of dates.

use jiff::civil::Date;

use crate::error::Error;
use crate::{MAX, too_many};

/// The number of a day: the day after has one more.
pub(crate) fn number(date: Date) -> i64 {
    // After Howard Hinnant: years begin in March, so that the day added in leap years is the last.
    let (month, day) = (i64::from(date.month()), i64::from(date.day()));
    let year = i64::from(date.year()) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year
}

/// Days from one to the other, below nought if the second is earlier.
pub(crate) fn between(from: Date, to: Date) -> i64 {
    number(to) - number(from)
}

/// So many days later.
pub(crate) fn later(date: Date, days: i64) -> Result<Date, Error> {
    let days = i32::try_from(days).map_err(|_| Error::TooLarge)?;
    let span = jiff::Span::new().try_days(days);
    span.and_then(|span| date.checked_add(span))
        .map_err(|_| Error::TooLarge)
}

/// So many months later: on `day`, or on the last of the month if it is shorter.
pub(crate) fn months_later(date: Date, months: i64, day: i8) -> Result<Date, Error> {
    let all = i64::from(date.year()) * 12 + i64::from(date.month()) - 1 + months;
    let year = i16::try_from(all.div_euclid(12)).map_err(|_| Error::TooLarge)?;
    let first = Date::new(year, all.rem_euclid(12) as i8 + 1, 1).map_err(|_| Error::TooLarge)?;
    let day = day.min(first.days_in_month());
    Date::new(first.year(), first.month(), day).map_err(|_| Error::TooLarge)
}

/// How far it is from one date to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// So many days: 7 is a week, 14 two.
    Days(u32),
    /// So many months: 1 is monthly, 3 quarterly, 12 yearly.
    Months {
        /// How many, 1 at least.
        months: u32,
        /// On which day, 1 to 31. In a shorter month it is the last one: 31 always means the last.
        day: i8,
    },
}

impl Step {
    pub(crate) fn check(self) -> Result<(), Error> {
        match self {
            Self::Days(1..) => Ok(()),
            Self::Months {
                months: 1..=1200,
                day: 1..=31,
            } => Ok(()),
            _ => Err(Error::BadInput("step")),
        }
    }

    /// The date `n` steps from `first`, before it if `n` is below nought.
    pub(crate) fn at(self, first: Date, n: i64) -> Result<Date, Error> {
        match self {
            Self::Days(days) => later(first, i64::from(days).saturating_mul(n)),
            Self::Months { months, day } => {
                months_later(first, i64::from(months).saturating_mul(n), day)
            }
        }
    }
}

/// Whether so many of these steps make a year: 12 of a month, 4 of three; with days about a year, 360 to 366.
pub(crate) fn fits(step: Step, year: u32) -> bool {
    match step {
        Step::Months { months, .. } => u64::from(months) * u64::from(year) == 12,
        Step::Days(days) => (360..=366).contains(&(u64::from(days) * u64::from(year))),
    }
}

/// Whether from one date to the next is one of so many periods in a year, moved by 10 days at most, and by less than half of it.
pub(crate) fn alike(from: Date, to: Date, year: u32) -> bool {
    // In quarters of a day, for all periods of a year together.
    let year = i64::from(year);
    let off = (between(from, to) * 4 * year - 1461).abs();
    off <= (40 * year).min(730)
}

/// So many dates: `first`, and each a step after the one before.
///
/// Every date is reckoned from the first, so the 31st comes back after a short month. Move what falls on a holiday yourself: calendars differ from country to country.
pub fn dates(first: Date, step: Step, count: usize) -> Result<Vec<Date>, Error> {
    step.check()?;
    if step.at(first, 0)? != first {
        // The 15th cannot be the first of dates on the 20th.
        return Err(Error::BadInput("first"));
    }
    too_many("dates", count, MAX)?;
    (0..count as i64).map(|n| step.at(first, n)).collect()
}

/// The days on which `count` periods begin, and the one on which the last ends.
pub(crate) fn bounds(start: Date, step: Step, count: usize) -> Result<Vec<Date>, Error> {
    step.check()?;
    if step.at(start, 0)? != start {
        return Err(Error::BadInput("step"));
    }
    (0..=count as i64).map(|n| step.at(start, n)).collect()
}
