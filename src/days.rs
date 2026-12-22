//! What part of a year lies between two days.

use jiff::civil::{Date, Weekday};

use crate::dates::{Step, between, later, months_later, number};
use crate::error::Error;

/// How days are counted, and how many make a year.
///
/// The first day does not count and the last one does, or the other way round: the number is the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayCount {
    /// Days / 360.
    Act360,
    /// Days / 364.
    Act364,
    /// Days / 365, in leap years too: ACT/365 (Fixed).
    Act365,
    /// Days / 366.
    Act366,
    /// Days / 365.25.
    Act36525,
    /// Days / 365 or 366: ACT/365L, by ICMA.
    Act365L {
        /// Coupons once a year: 366 if there is a 29 February after the first day and up to the last. Else 366 if the last day is in a leap year.
        yearly: bool,
    },
    /// Days without any 29 February / 365: NL/365.
    NoLeap,
    /// Those in leap years / 366, the others / 365: ACT/ACT by ISDA.
    ActActIsda,
    /// Days / (days of the coupon period × coupon periods in a year): ACT/ACT by ICMA. A span over several periods is the sum of its parts.
    ActActIcma {
        /// The day of any coupon.
        coupon: Date,
        /// Months from one coupon to the next.
        months: u32,
        /// The day of the month coupons are paid on, which `coupon` has to be on; 31 is always the last.
        day: i8,
    },
    /// Whole years back from the last day; the days left / 366 if there is a 29 February in them, else / 365: ACT/ACT by the AFB, "Euro".
    ActActAfb,
    /// Months of 30 days / 360, 30/360 by ISDA or "Bond Basis": the 31st is the 30th, at the end only if the first day is one, too.
    Thirty360,
    /// The same with the last of February as the 30th: 30/360 US, YEARFRAC with basis 0.
    Thirty360Us,
    /// Both 31sts are the 30th: 30E/360, "Eurobond Basis".
    Thirty360E,
    /// Both last days of a month are the 30th, but not the end of February on the day everything ends: 30E/360 by ISDA, German.
    Thirty360EIsda {
        /// The day everything ends.
        end: Date,
    },
    /// The 31st at the start is the 30th, at the end the 1st of the next month: 30E+/360.
    Thirty360EPlus,
    /// As `Thirty360E`, both 31sts are the 30th, / 365: 30E/365.
    Thirty365,
    /// Working days, the first one counted and the last one not / a number of them: BUS/252.
    Business(Calendar),
    /// Always a whole year, however long it is: 1/1.
    Whole,
    /// The rate is one for a day: 0.0005 is 0.05 % a day.
    PerDay,
}

/// The days nobody works: for [`DayCount::Business`], and to move what falls on one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    rest: [bool; 7],
    working: i64,
    holidays: Vec<i64>,
    year: u32,
}

/// Where a day goes on which nobody works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roll {
    /// To the next working day.
    Following,
    /// To the next one, but to the one before if that is in another month.
    ModifiedFollowing,
    /// To the working day before.
    Preceding,
    /// To the one before, but to the next one if that is in another month.
    ModifiedPreceding,
}

impl Calendar {
    /// The days of the week without work, the holidays in any order, and how many working days make a year.
    pub fn new(rest: &[Weekday], holidays: &[Date], year: u32) -> Result<Self, Error> {
        crate::too_many("holidays", holidays.len(), crate::MAX)?;
        if year == 0 {
            return Err(Error::BadInput("year"));
        }
        let mut week = [false; 7];
        for day in rest {
            if let Some(day) = week.get_mut(day.to_monday_zero_offset() as usize) {
                *day = true;
            }
        }
        if week.iter().all(|rest| *rest) {
            return Err(Error::BadInput("rest"));
        }
        let mut all: Vec<i64> = holidays
            .iter()
            .filter(|day| !rest.contains(&day.weekday()))
            .map(|day| number(*day))
            .collect();
        all.sort_unstable();
        all.dedup();
        Ok(Self {
            rest: week,
            working: week.iter().filter(|rest| !**rest).count() as i64,
            holidays: all,
            year,
        })
    }

    /// Whether this is a working day.
    pub fn works(&self, day: Date) -> bool {
        let week = day.weekday().to_monday_zero_offset() as usize;
        let rest = self.rest.get(week).copied().unwrap_or_default();
        !rest && self.holidays.binary_search(&number(day)).is_err()
    }

    /// The day itself if it is a working day, else the one it is moved to.
    pub fn roll(&self, day: Date, roll: Roll) -> Result<Date, Error> {
        let to = |mut day: Date, step: i64| {
            while !self.works(day) {
                day = later(day, step)?;
            }
            Ok(day)
        };
        let moved = match roll {
            Roll::Following | Roll::ModifiedFollowing => to(day, 1)?,
            Roll::Preceding | Roll::ModifiedPreceding => to(day, -1)?,
        };
        if moved.month() == day.month() {
            return Ok(moved);
        }
        match roll {
            Roll::ModifiedFollowing => to(day, -1),
            Roll::ModifiedPreceding => to(day, 1),
            _ => Ok(moved),
        }
    }

    /// Working days from the first (with it) to the last (without it).
    fn count(&self, from: Date, to: Date) -> i64 {
        let (start, end) = (number(from), number(to));
        let weeks = (end - start) / 7;
        let first = from.weekday().to_monday_zero_offset() as usize;
        let left = ((end - start) % 7) as usize;
        let rest = self.rest.iter().cycle().skip(first).take(left);
        let days = weeks * self.working + rest.filter(|rest| !**rest).count() as i64;
        let before = |day| self.holidays.partition_point(|holiday| *holiday < day) as i64;
        days - (before(end) - before(start))
    }
}

/// A part of a year: `over` / `under`, not shortened, so that it can be read: 46 / 360.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    /// Days between the two, as the convention counts them.
    pub days: i64,
    /// Years: this …
    pub over: i64,
    /// … divided by this.
    pub under: i64,
}

fn leap(year: i16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Every 29 February up to and with this day.
fn leap_days(date: Date) -> i64 {
    let past = date.month() > 2 || date.month() == 2 && date.day() == 29;
    let year = i64::from(date.year()) - i64::from(!past);
    year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400)
}

fn long(year: i16) -> i64 {
    if leap(year) { 366 } else { 365 }
}

fn is_last(date: Date) -> bool {
    date.day() == date.days_in_month()
}

/// Days of the first and the last month as 30/360 has them, and the months between.
fn thirty(from: Date, to: Date, first: i64, last: i64) -> i64 {
    let months = |date: Date| i64::from(date.year()) * 12 + i64::from(date.month());
    30 * (months(to) - months(from)) + last - first
}

/// What part of a year it is from one day to another.
pub fn count(from: Date, to: Date, how: &DayCount) -> Result<Span, Error> {
    let days = between(from, to);
    if days < 0 {
        return Err(Error::BadInput("to"));
    }
    let of = |over, under| Span {
        days: over,
        over,
        under,
    };
    let (first, last) = (i64::from(from.day()), i64::from(to.day()));
    let months = |first, last, under| of(thirty(from, to, first, last), under);
    Ok(match how {
        DayCount::Act360 => of(days, 360),
        DayCount::Act364 => of(days, 364),
        DayCount::Act365 => of(days, 365),
        DayCount::Act366 => of(days, 366),
        DayCount::Act36525 => Span {
            days,
            over: days * 4,
            under: 1461,
        },
        DayCount::Act365L { yearly } => {
            let more = if *yearly {
                leap_days(to) > leap_days(from)
            } else {
                leap(to.year())
            };
            of(days, if more { 366 } else { 365 })
        }
        DayCount::NoLeap => of(days - leap_days(to) + leap_days(from), 365),
        DayCount::ActActIsda => isda(from, to, days),
        DayCount::ActActIcma {
            coupon,
            months,
            day,
        } => icma(from, to, *coupon, *months, *day)?,
        DayCount::ActActAfb => afb(from, to, days)?,
        DayCount::Thirty360 => {
            let first = first.min(30);
            let last = if first == 30 { last.min(30) } else { last };
            months(first, last, 360)
        }
        DayCount::Thirty360Us => {
            let february = |date: Date| date.month() == 2 && is_last(date);
            let start = if february(from) { 30 } else { first.min(30) };
            let last = if february(from) && february(to) {
                30
            } else if start == 30 {
                last.min(30)
            } else {
                last
            };
            months(start, last, 360)
        }
        DayCount::Thirty360E => months(first.min(30), last.min(30), 360),
        DayCount::Thirty365 => months(first.min(30), last.min(30), 365),
        DayCount::Thirty360EIsda { end } => {
            let start = if is_last(from) { 30 } else { first };
            let whole = is_last(to) && !(to.month() == 2 && to == *end);
            months(start, if whole { 30 } else { last }, 360)
        }
        // The 1st of the next month is one day after the 30th.
        DayCount::Thirty360EPlus => months(first.min(30), last, 360),
        DayCount::Business(calendar) => of(calendar.count(from, to), i64::from(calendar.year)),
        DayCount::Whole => Span {
            days,
            over: 1,
            under: 1,
        },
        DayCount::PerDay => of(days, 1),
    })
}

fn isda(from: Date, to: Date, days: i64) -> Span {
    let (first, last) = (from.year(), to.year());
    if first == last {
        return Span {
            days,
            over: days,
            under: long(first),
        };
    }
    let start = |year: i16| number(Date::constant(year, 1, 1));
    let head = start(first) + long(first) - number(from);
    let tail = number(to) - start(last);
    let years = i64::from(last - first - 1);
    let (a, b) = (long(first), long(last));
    let (over, under) = if a == b {
        (head + tail + years * a, a)
    } else {
        (head * b + tail * a + years * a * b, a * b)
    };
    Span { days, over, under }
}

fn icma(from: Date, to: Date, coupon: Date, months: u32, day: i8) -> Result<Span, Error> {
    let step = Step::Months { months, day };
    step.check()?;
    if step.at(coupon, 0)? != coupon {
        // The 15th is no coupon of those on the 1st.
        return Err(Error::BadInput("coupon"));
    }
    let months = i64::from(months);
    let whole = |date: Date| i64::from(date.year()) * 12 + i64::from(date.month());
    // The last coupon day that is not after `from`.
    let mut n = (whole(from) - whole(coupon)).div_euclid(months);
    while step.at(coupon, n + 1)? <= from {
        n += 1;
    }
    while step.at(coupon, n)? > from {
        n -= 1;
    }
    let period =
        |n| -> Result<(Date, Date), Error> { Ok((step.at(coupon, n)?, step.at(coupon, n + 1)?)) };
    // A part of a period is days / its length, and each is months / 12 of a year.
    let year = |over: i64, under: i64| {
        if 12 % months == 0 {
            (over, under * (12 / months))
        } else {
            (over * months, under * 12)
        }
    };
    let days = between(from, to);
    let (start, end) = period(n)?;
    if to <= end {
        let (over, under) = year(days, between(start, end));
        return Ok(Span { days, over, under });
    }
    let mut last = n + (whole(to) - whole(from)).div_euclid(months) + 1;
    while step.at(coupon, last)? > to {
        last -= 1;
    }
    let (open, close) = period(last)?;
    let (a, b) = (between(start, end), between(open, close));
    let (head, tail) = (between(from, end), between(open, to));
    let full = last - n - 1;
    let (over, under) = if a == b {
        (head + tail + full * a, a)
    } else {
        (head * b + tail * a + full * a * b, a * b)
    };
    let (over, under) = year(over, under);
    Ok(Span { days, over, under })
}

fn afb(from: Date, to: Date, days: i64) -> Result<Span, Error> {
    // From the end back by whole years; from 28 February to the 29th where there is one.
    let back = |years: i64| -> Result<Date, Error> {
        let date = months_later(to, -12 * years, to.day())?;
        if years > 0 && to.month() == 2 && to.day() == 28 && leap(date.year()) {
            return later(date, 1);
        }
        Ok(date)
    };
    let mut years = i64::from(to.year()) - i64::from(from.year());
    if back(years)? < from {
        years -= 1;
    }
    let until = back(years)?;
    let left = between(from, until);
    let has = leap_days(later(until, -1)?) > leap_days(later(from, -1)?);
    let under = if left > 0 && has { 366 } else { 365 };
    Ok(Span {
        days,
        over: years * under + left,
        under,
    })
}
