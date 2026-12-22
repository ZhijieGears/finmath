//! What payments at different times are worth together, and the rate that makes them worth nought.

use std::cell::Cell;
use std::cmp::Ordering;

use jiff::civil::Date;

use crate::dates::{between, later, months_later};
use crate::days::{DayCount, Span, count};
use crate::decimal::{Decimal, Digits, Rounding};
use crate::error::Error;
use crate::{MAX, MAX_STEPS, too_many};

/// A payment and its day. Money that comes in is above nought, money that goes out below.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Flow {
    /// The day.
    pub date: Date,
    /// In the smallest unit.
    pub amount: i64,
}

/// What whole periods are counted in; days are what is left over.
///
/// Months are counted back from a payment to the same day of an earlier month, and `day` says which day that is where the date alone does not: 28 February may be the 28th, the 30th of a month that has none, or the last. It is the day of the month payments were agreed for, as in [`Step::Months`](crate::Step::Months): 30 for the 30th, 31 for the last of each month. A payment on that day, or on the last of a shorter month, is counted back to that day; any other to the day it has itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Days.
    Days,
    /// So many weeks.
    Weeks(u32),
    /// Half months: 24 a year.
    HalfMonths {
        /// The day of the month payments are for, 1 to 31; of two, the later one.
        day: i8,
    },
    /// Months.
    Months {
        /// So many are one unit.
        months: u32,
        /// The day of the month payments are for, 1 to 31.
        day: i8,
    },
    /// Years.
    Years {
        /// The day of the month payments are for, 1 to 31.
        day: i8,
    },
}

impl Unit {
    /// The day of the month a payment is for.
    fn day(self, date: Date) -> i8 {
        match self {
            Self::HalfMonths { day } | Self::Months { day, .. } | Self::Years { day }
                if date.day() == date.days_in_month() =>
            {
                day.max(date.day())
            }
            _ => date.day(),
        }
    }
}

/// How the time from the first payment to another is measured, and what the rate means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Time {
    /// By days, for a yearly effective rate. With [`DayCount::Act365`] it is the XIRR of spreadsheets.
    Days(DayCount),
    /// For the yearly cost of a credit (APR, TAEG, TAE, effektiver Jahreszins) as in Directives 2008/48/EC and (EU) 2023/2225: whole weeks (1/52), months (1/12) or years back from each payment, then the days left / 365 or 366, whichever the year that ends with them has. A week, a month or a year.
    Eu(Unit),
    /// For the annual percentage rate by the actuarial method of Regulation Z, Appendix J, of the United States: whole unit-periods back from each payment, and simple interest for the part that is left. The rate is that of a unit-period times those in a year. Months up to 11, weeks up to 52. A loan of less than a year that is repaid at once has a rule of its own there, (b)(5)(vi) and (vii), which this is not.
    Us(Unit),
}

impl Time {
    /// Units in a year if the rate is that of a unit times their number, else 1.
    fn units(&self) -> Result<Span, Error> {
        let span = |over, under| {
            Ok(Span {
                days: 0,
                over,
                under,
            })
        };
        if let Self::Eu(unit) | Self::Us(unit) = self
            && let Unit::HalfMonths { day } | Unit::Months { day, .. } | Unit::Years { day } = unit
            && !(1..=31).contains(day)
        {
            return Err(Error::BadInput("time"));
        }
        match self {
            Self::Days(_)
            | Self::Eu(Unit::Weeks(1) | Unit::Months { months: 1, .. } | Unit::Years { .. }) => {
                span(1, 1)
            }
            Self::Us(Unit::Days) => span(365, 1),
            Self::Us(Unit::Weeks(n @ 1..=52)) => span(52, i64::from(*n)),
            Self::Us(Unit::HalfMonths { .. }) => span(24, 1),
            Self::Us(Unit::Months {
                months: n @ 1..=11, ..
            }) => span(12, i64::from(*n)),
            Self::Us(Unit::Years { .. }) => span(1, 1),
            _ => Err(Error::BadInput("time")),
        }
    }

    fn between(&self, first: Date, date: Date) -> Result<Distance, Error> {
        let none = Span {
            days: 0,
            over: 0,
            under: 1,
        };
        let days = between(first, date);
        let whole = |span| Distance {
            time: span,
            simple: none,
        };
        // As many whole units as fit, back from the date, and the day reached.
        let on = match self {
            Self::Eu(unit) | Self::Us(unit) => unit.day(date),
            Self::Days(_) => date.day(),
        };
        let back = |months: i64| -> Result<(i64, Date), Error> {
            let gap = i64::from(date.year() - first.year()) * 12 + i64::from(date.month())
                - i64::from(first.month());
            let mut n = gap / months;
            loop {
                let day = months_later(date, -n * months, on)?;
                if day >= first {
                    return Ok((n, day));
                }
                n -= 1;
            }
        };
        Ok(match self {
            Self::Days(how) => whole(count(first, date, how)?),
            Self::Eu(unit) => {
                let (n, year, day) = match unit {
                    Unit::Weeks(_) => (days / 7, 52, later(date, -(days / 7) * 7)?),
                    Unit::Months { .. } => back(1).map(|(n, day)| (n, 12, day))?,
                    _ => back(12).map(|(n, day)| (n, 1, day))?,
                };
                let left = between(first, day);
                let long = between(months_later(day, -12, day.day())?, day);
                let (over, under) = if left == 0 {
                    (n, year)
                } else {
                    (n * long + left * year, year * long)
                };
                whole(Span { days, over, under })
            }
            Self::Us(unit) => {
                let (n, over, under) = match unit {
                    Unit::Days => (days, 0, 1),
                    Unit::Weeks(weeks) => {
                        let long = i64::from(*weeks) * 7;
                        (days / long, days % long, long)
                    }
                    Unit::Months { months: 1, .. } => {
                        let (n, day) = back(1)?;
                        (n, between(first, day), 30)
                    }
                    Unit::HalfMonths { .. } | Unit::Months { .. } => {
                        let long = if let Unit::Months { months, .. } = unit {
                            i64::from(*months) * 30
                        } else {
                            15
                        };
                        let (n, day) = back(1)?;
                        let all = n * 30 + between(first, day);
                        (all / long, all % long, long)
                    }
                    Unit::Years { .. } => {
                        let (n, day) = back(12)?;
                        let mut months = 0;
                        while months_later(day, -months, on)? > first {
                            months += 1;
                        }
                        if months_later(day, -months, on)? == first {
                            (n, months, 12)
                        } else {
                            (n, between(first, day), 365)
                        }
                    }
                };
                Distance {
                    time: Span {
                        days,
                        over: n,
                        under: 1,
                    },
                    simple: Span {
                        days: 0,
                        over,
                        under,
                    },
                }
            }
        })
    }
}

/// How far a payment is from the first one, in years or units.
#[derive(Clone, Copy)]
struct Distance {
    time: Span,
    simple: Span,
}

/// A payment and what it is worth on the day of the first one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorthStep {
    /// The payment.
    pub amount: i64,
    /// Periods, years, or whole units for [`Time::Us`].
    pub time: Span,
    /// The part of a unit with simple interest, for [`Time::Us`]; else 0 / 1.
    pub simple: Span,
    /// What 1 is worth.
    pub factor: Decimal,
    /// The payment times the factor, not rounded.
    pub worth: Decimal,
}

/// What [`npv`] and [`xnpv`] return.
#[derive(Clone, Debug, PartialEq)]
pub struct Worth {
    /// All together, not rounded.
    pub exact: Decimal,
    /// The same, rounded.
    pub amount: i64,
    /// Each payment, in the order given.
    pub steps: Vec<WorthStep>,
}

/// The rates found by [`irr`] and [`xirr`].
///
/// Looked for between −99.99 % and 1,000,000 %. In that range none is missing: where that cannot be told, it is in `unsure`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rates {
    /// Every rate that makes the payments worth nought, the lowest first.
    pub rates: Vec<Decimal>,
    /// From where to where they come so near to nought that nobody can say whether they reach it: a rate that only touches it, or two almost the same.
    pub unsure: Vec<(Decimal, Decimal)>,
}

impl Rates {
    /// The rate, if there is one and only one.
    pub fn only(&self) -> Result<Decimal, Error> {
        match (self.rates.as_slice(), self.unsure.is_empty()) {
            ([rate], true) => Ok(*rate),
            ([], true) => Err(Error::NoRate),
            _ => Err(Error::SeveralRates),
        }
    }

    /// The one that is nearest to an estimate, such as the rate of the contract: what comes of looking for it by iteration from there, as Regulation Z has it in appendix J, (b)(9). [`Error::SeveralRates`] if two are as near, or one that is `unsure` may be nearer.
    pub fn near(&self, estimate: Decimal) -> Result<Decimal, Error> {
        estimate.sound()?;
        let far = |rate: Decimal| (rate - estimate).abs();
        let mut best: Option<Decimal> = None;
        let mut alike = false;
        for rate in &self.rates {
            let old = best.map_or(Ordering::Greater, |best| {
                far(best)
                    .partial_cmp(&far(*rate))
                    .unwrap_or(Ordering::Equal)
            });
            match old {
                Ordering::Greater => (best, alike) = (Some(*rate), false),
                Ordering::Equal => alike |= best != Some(*rate),
                Ordering::Less => {}
            }
        }
        let nearer = |(low, high): &(Decimal, Decimal)| {
            let inside = *low <= estimate && estimate <= *high;
            inside || best.is_none_or(|best| far(*low).min(far(*high)) <= far(best))
        };
        if alike || self.unsure.iter().any(nearer) {
            return Err(Error::SeveralRates);
        }
        best.ok_or(Error::NoRate)
    }
}

/// What payments are worth now, one each period and the first of them now, at a rate for one period.
///
/// Spreadsheets take the first of `NPV` to be one period away: put a 0 in front for that.
pub fn npv(amounts: &[i64], rate: Decimal, rounding: Rounding) -> Result<Worth, Error> {
    let flows = periods(amounts)?;
    worth(&flows, Decimal::ONE, rate, rounding)
}

/// What payments are worth on the day of the first of them, at a yearly rate.
pub fn xnpv(
    flows: &[Flow],
    time: &Time,
    rate: Decimal,
    rounding: Rounding,
) -> Result<Worth, Error> {
    let units = time.units()?;
    let flows = dated(flows, time)?;
    worth(
        &flows,
        Decimal::whole(units.over) / Decimal::whole(units.under),
        rate,
        rounding,
    )
}

/// The rates for one period at which payments are worth nought: one payment each period, the first of them now.
pub fn irr(amounts: &[i64], digits: Digits) -> Result<Rates, Error> {
    Search::new(&periods(amounts)?, Decimal::ONE)?.rates(digits)
}

/// The yearly rates at which payments are worth nought, given in any order: XIRR, or the yearly cost of a loan (APR), as [`Time`] says.
pub fn xirr(flows: &[Flow], time: &Time, digits: Digits) -> Result<Rates, Error> {
    let units = time.units()?;
    let units = Decimal::whole(units.over) / Decimal::whole(units.under);
    too_many("flows", flows.len(), MAX)?;
    if flows.is_empty() {
        return Err(Error::BadInput("flows"));
    }
    // Nothing paid is no payment: time does not begin with it.
    let paid: Vec<Flow> = flows
        .iter()
        .filter(|flow| flow.amount != 0)
        .copied()
        .collect();
    if paid.is_empty() {
        return Search::new(&[], units)?.rates(digits);
    }
    Search::new(&dated(&paid, time)?, units)?.rates(digits)
}

/// The rate for one period if what goes out is borrowed at one rate and what comes in is put away at another until the end: MIRR. There is always one, and one only.
pub fn mirr(
    amounts: &[i64],
    borrowed: Decimal,
    put_away: Decimal,
    digits: Digits,
) -> Result<Decimal, Error> {
    digits.check("digits")?;
    too_many("amounts", amounts.len(), MAX)?;
    let one = Decimal::ONE;
    let (cost, gain) = (one + borrowed, one + put_away);
    if !cost.is_more() {
        return Err(Error::BadInput("borrowed"));
    }
    if !gain.is_more() {
        return Err(Error::BadInput("put_away"));
    }
    // What goes out as it is worth at the start, what comes in as it is worth at the end.
    let (mut out, mut back) = (Decimal::ZERO, Decimal::ZERO);
    for amount in amounts.iter().rev() {
        out = out / cost + Decimal::whole((*amount).min(0));
    }
    for amount in amounts {
        back = back * gain + Decimal::whole((*amount).max(0));
    }
    if out.is_zero() || back.is_zero() {
        return Err(Error::NoRate);
    }
    let periods = Decimal::whole(amounts.len() as i64 - 1);
    ((back / -out).raise(one / periods) - one).round(digits)
}

fn periods(amounts: &[i64]) -> Result<Vec<(i64, Distance)>, Error> {
    too_many("amounts", amounts.len(), MAX)?;
    let place = |over| Span {
        days: 0,
        over,
        under: 1,
    };
    let each = amounts.iter().zip(0..);
    Ok(each
        .map(|(amount, at)| {
            let distance = Distance {
                time: place(at),
                simple: place(0),
            };
            (*amount, distance)
        })
        .collect())
}

fn dated(flows: &[Flow], time: &Time) -> Result<Vec<(i64, Distance)>, Error> {
    too_many("flows", flows.len(), MAX)?;
    let first = flows.iter().map(|flow| flow.date).min();
    let first = first.ok_or(Error::BadInput("flows"))?;
    flows
        .iter()
        .map(|flow| Ok((flow.amount, time.between(first, flow.date)?)))
        .collect()
}

/// Powers of 1 + rate, for times that are mostly a little apart.
struct Powers {
    base: Decimal,
    /// The root for the last denominator.
    root: (i64, Decimal),
    /// The last time as whole periods and what is left over, and what 1 is worth for each.
    last: (i64, Decimal, i64, Decimal),
}

impl Powers {
    fn new(base: Decimal) -> Self {
        Self {
            base,
            root: (1, Decimal::ONE / base),
            last: (0, Decimal::ONE, 0, Decimal::ONE),
        }
    }

    /// The same as `factor` for times that only become later, going on from the one before: a few multiplications instead of a power. Each may be wrong in the last of 38 digits, and there are at most [`MAX`] of them.
    fn next(&mut self, distance: &Distance, rate: Decimal) -> Decimal {
        let Span { over, under, .. } = distance.time;
        if under != self.root.0 {
            let part = Decimal::ONE / Decimal::whole(under);
            self.root = (under, self.base.raise(-part));
            (self.last.2, self.last.3) = (0, Decimal::ONE);
        }
        let grow = |from: &mut i64, worth: &mut Decimal, to: i64, by: Decimal| {
            match to - *from {
                0 => {}
                1 => *worth = *worth * by,
                more @ 2.. => *worth = *worth * by.power(more as u32),
                _ => *worth = by.power(to as u32),
            }
            *from = to;
        };
        let (whole, whole_worth, left, left_worth) = &mut self.last;
        if over / under != *whole {
            grow(whole, whole_worth, over / under, Decimal::ONE / self.base);
        }
        grow(left, left_worth, over % under, self.root.1);
        let all = match *left {
            0 => *whole_worth,
            _ => *whole_worth * *left_worth,
        };
        simply(all, distance, rate)
    }

    /// What 1 is worth so long before.
    fn factor(&mut self, distance: &Distance, rate: Decimal) -> Decimal {
        let Span { over, under, .. } = distance.time;
        if under != self.root.0 {
            let part = Decimal::ONE / Decimal::whole(under);
            self.root = (under, self.base.raise(-part));
        }
        let mut all = Decimal::ONE;
        let (whole, left) = (over / under, over % under);
        if whole > 0 {
            all = Decimal::ONE / self.base.power(whole as u32);
        }
        if left > 0 {
            all = all * self.root.1.power(left as u32);
        }
        simply(all, distance, rate)
    }
}

/// The part with simple interest on top.
fn simply(all: Decimal, distance: &Distance, rate: Decimal) -> Decimal {
    if distance.simple.over == 0 {
        return all;
    }
    let part = rate.times(distance.simple.over, distance.simple.under);
    all / (Decimal::ONE + part)
}

fn worth(
    flows: &[(i64, Distance)],
    units: Decimal,
    rate: Decimal,
    rounding: Rounding,
) -> Result<Worth, Error> {
    rounding.check("rounding")?;
    let rate = rate / units;
    let base = Decimal::ONE + rate;
    if !base.is_more() {
        return Err(Error::BadInput("rate"));
    }
    let mut powers = Powers::new(base);
    let mut exact = Decimal::ZERO;
    let mut steps = Vec::with_capacity(flows.len());
    for (amount, distance) in flows {
        let factor = powers.factor(distance, rate);
        let worth = Decimal::whole(*amount) * factor;
        exact = exact + worth;
        steps.push(WorthStep {
            amount: *amount,
            time: distance.time,
            simple: distance.simple,
            factor: factor.sound()?,
            worth: worth.sound()?,
        });
    }
    Ok(Worth {
        amount: exact.money(rounding)?,
        exact,
        steps,
    })
}

/// The lowest and the highest rate looked for.
const LOW: f64 = -0.9999;
const HIGH: f64 = 10_000.0;
/// A payment as it is searched with: its time in years or units, and the part with simple interest.
struct Term {
    amount: f64,
    time: f64,
    simple: f64,
}

/// Derivatives looked at.
const LEVELS: i32 = 8;
/// How much longer a term takes with all digits than with floating point numbers.
const DECIMAL: usize = 10;
/// So many terms with floating point numbers take as long as a step elsewhere.
const FLOATS: usize = 5;

/// What is known of a sum at a rate.
#[derive(Clone, Copy)]
struct Sign {
    /// Below nought or above; none if it is nought or too near.
    less: Option<bool>,
    nought: bool,
}

/// Finds every rate there is.
///
/// With s, the logarithm of 1 + rate, each payment is worth a × e^(q × s): a sum of powers whose derivatives are such sums again, and each of its terms only grows or only falls. So on a stretch the sum and its derivatives are bounded by what their terms are at both ends. If the bounds leave out nought for one of the derivatives, the one before it has one root at most, and the signs at the ends say whether; the one before that has one at most between those, and so on back to the sum itself. Everything else is halved, until it is too narrow. The bounds are reckoned with floating point numbers and a margin for their errors; the signs and the rates themselves with all digits.
struct Search {
    flows: Vec<(i64, Distance)>,
    terms: Vec<Term>,
    /// The times, with all digits.
    times: Vec<Decimal>,
    /// Terms gone through so far.
    steps: Cell<usize>,
    units: Decimal,
    longest: f64,
    /// Changes of the sign from one payment to the next.
    changes: usize,
    simple: bool,
}

impl Search {
    fn new(flows: &[(i64, Distance)], units: Decimal) -> Result<Self, Error> {
        let years = |span: Span| span.over as f64 / span.under as f64;
        let mut flows: Vec<_> = flows
            .iter()
            .filter(|(amount, _)| *amount != 0)
            .copied()
            .collect();
        let key = |(_, d): &(i64, Distance)| (d.time.days, years(d.time), years(d.simple));
        flows.sort_by(|a, b| {
            let (a, b) = (key(a), key(b));
            (a.1 + a.2).total_cmp(&(b.1 + b.2)).then(a.0.cmp(&b.0))
        });
        // Payments at the same time are one.
        let mut all: Vec<(i64, Distance)> = Vec::with_capacity(flows.len());
        for (amount, distance) in flows {
            match all.last_mut() {
                Some(last) if key(last) == key(&(amount, distance)) => {
                    last.0 = last.0.checked_add(amount).ok_or(Error::TooLarge)?;
                }
                _ => all.push((amount, distance)),
            }
        }
        all.retain(|(amount, _)| *amount != 0);
        let changes = all.windows(2).filter(|two| match two {
            [a, b] => (a.0 < 0) != (b.0 < 0),
            _ => false,
        });
        let changes = changes.count();
        let terms: Vec<Term> = all
            .iter()
            .map(|(amount, distance)| Term {
                amount: *amount as f64,
                time: years(distance.time),
                simple: years(distance.simple),
            })
            .collect();
        Ok(Self {
            times: all
                .iter()
                .map(|(_, distance)| {
                    Decimal::whole(distance.time.over) / Decimal::whole(distance.time.under)
                })
                .collect(),
            steps: Cell::new(0),
            longest: terms.iter().map(|term| term.time).fold(0.0, f64::max),
            simple: terms.iter().any(|term| term.simple > 0.0),
            flows: all,
            terms,
            units,
            changes,
        })
    }

    /// Counts work: so many times through all terms.
    fn walked(&self, times: usize) -> Result<(), Error> {
        self.steps.set(self.steps.get() + times * self.terms.len());
        too_many("steps", self.steps.get() / FLOATS, MAX_STEPS)
    }

    fn rates(&self, digits: Digits) -> Result<Rates, Error> {
        digits.check("digits")?;
        let mut out = Rates {
            rates: Vec::new(),
            unsure: Vec::new(),
        };
        if self.changes == 0 {
            // All have the same sign, or there is nothing at all.
            return Ok(out);
        }
        let mut found = Vec::new();
        if self.changes == 1 && !self.simple {
            // Then there is one at most (Descartes, also for times that are not whole).
            found.extend(self.only()?);
        } else {
            let (some, unsure) = self.scan()?;
            found = some;
            for (low, high) in unsure {
                let low =
                    (Decimal::of_rough(low) * self.units).round(crate::Way::Floor.digits(12))?;
                let high =
                    (Decimal::of_rough(high) * self.units).round(crate::Way::Ceiling.digits(12))?;
                out.unsure.push((low, high));
            }
        }
        for rate in found {
            out.rates.push((rate * self.units).round(digits)?);
        }
        Ok(out)
    }

    /// What the powers are counted from: below nought payments far away are worth most, and are seen from the last one so that nothing leaves the range.
    fn origin(&self, rate: f64) -> f64 {
        if rate < 0.0 { self.longest } else { 0.0 }
    }

    /// A derivative of the sum, and its slope by the rate; both times the same number above nought.
    fn rough(&self, rate: f64, level: i32, from: f64) -> (f64, f64) {
        let grown = rate.ln_1p();
        let near = self.origin(rate);
        let (mut sum, mut slope) = (0.0, 0.0);
        for term in &self.terms {
            let part = 1.0 + term.simple * rate;
            let worth =
                term.amount * (from - term.time).powi(level) * ((near - term.time) * grown).exp()
                    / part;
            sum += worth;
            slope -= worth * (term.time / (1.0 + rate) + term.simple / part);
        }
        (sum, slope)
    }

    /// The same derivative with all digits, and all its terms without their signs.
    fn sum(&self, rate: Decimal, level: i32, from: f64) -> Result<(Decimal, Decimal), Error> {
        self.walked(DECIMAL)?;
        let mut powers = Powers::new(Decimal::ONE + rate);
        let from = if from > 0.0 { self.times.last() } else { None };
        let from = from.copied().unwrap_or_default();
        let (mut sum, mut size) = (Decimal::ZERO, Decimal::ZERO);
        for ((amount, distance), time) in self.flows.iter().zip(&self.times) {
            let mut worth = Decimal::whole(*amount) * powers.next(distance, rate);
            if level > 0 {
                worth = worth * (from - *time).power(level as u32);
            }
            sum = sum + worth;
            size = size + worth.abs();
        }
        Ok((sum, size))
    }

    /// Whether a derivative is below nought at a rate; `None` where it is nought, or too little to be told.
    fn sign(&self, rate: Decimal, level: i32, from: f64) -> Result<Sign, Error> {
        self.walked(1)?;
        // With floating point numbers first: that says it unless nearly everything cancels out.
        let near = rate.rough();
        let grown = near.ln_1p();
        let origin = self.origin(near);
        let (mut sum, mut size) = (0.0, 0.0);
        for term in &self.terms {
            let worth =
                term.amount * (from - term.time).powi(level) * ((origin - term.time) * grown).exp()
                    / (1.0 + term.simple * near);
            sum += worth;
            size += worth.abs();
        }
        let long = self.longest * (4.0 * grown.abs() + near.abs() / (1.0 + near));
        let error = f64::EPSILON * (32.0 + self.terms.len() as f64 + long);
        if sum.abs() > 2.0 * size * error && size.is_finite() {
            return Ok(Sign {
                less: Some(sum < 0.0),
                nought: false,
            });
        }
        let (sum, size) = self.sum(rate, level, from)?;
        let told = sum.abs() > size * Decimal::DIM;
        Ok(Sign {
            less: told.then_some(sum.is_less()),
            nought: sum.is_zero(),
        })
    }

    /// The one rate there is if the sign changes once.
    fn only(&self) -> Result<Option<Decimal>, Error> {
        let sign = |rate: f64| self.rough(rate, 0, 0.0).0 > 0.0;
        let at_nought = sign(0.0);
        // Outwards from nought, on the side where the sign becomes another.
        let mut near = 0.0;
        let last = self.terms.last().is_some_and(|term| term.amount > 0.0);
        let steps: &[f64] = if last == at_nought {
            // Far below nought only the last payment counts, so there it is as at nought: look above.
            &[0.001, 0.01, 0.05, 0.2, 1.0, 10.0, 100.0, HIGH]
        } else {
            &[-0.001, -0.01, -0.05, -0.2, -0.5, -0.9, -0.99, LOW]
        };
        for far in steps {
            if sign(*far) != at_nought {
                return self.refine(near, *far, 0, 0.0).map(Some);
            }
            near = *far;
        }
        // Exactly at the end, or beyond it.
        let end = Decimal::of_rough(near);
        Ok(self.sum(end, 0, 0.0)?.0.is_zero().then_some(end))
    }

    /// Whether a derivative can be nought on a stretch.
    fn can_be_nought(&self, low: f64, high: f64, level: i32) -> bool {
        let from = self.origin(low);
        let (a, b) = (low.ln_1p(), high.ln_1p());
        let (mut least, mut most, mut size) = (0.0, 0.0, 0.0);
        for term in &self.terms {
            let power = from - term.time;
            let part = |rate: f64| 1.0 + term.simple * rate;
            // The power grows with the rate or falls; the part with simple interest always falls.
            let (x, y) = ((power * a).exp(), (power * b).exp());
            let (mut x, mut y) = (x.min(y) / part(high), x.max(y) / part(low));
            if term.simple > 0.0 && level == 1 {
                let bend = |rate: f64| term.simple * (1.0 + rate) / part(rate);
                let (first, last) = (power - bend(high), power - bend(low));
                let all = [x * first, x * last, y * first, y * last];
                x = all.iter().copied().fold(f64::INFINITY, f64::min);
                y = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            } else {
                let by = power.powi(level);
                (x, y) = (x * by, y * by);
            }
            (x, y) = (x * term.amount, y * term.amount);
            least += x.min(y);
            most += x.max(y);
            size += x.abs().max(y.abs());
        }
        // What floating point numbers may be wrong by: each term by its power, which errs with the exponent, and the sum.
        let long = self.longest * a.abs().max(b.abs());
        let error = f64::EPSILON * (16.0 + self.terms.len() as f64 + 4.0 * long);
        least - size * error <= 0.0 && most + size * error >= 0.0
    }

    /// Every rate, and the stretches where it cannot be told.
    #[allow(clippy::type_complexity, reason = "used once")]
    fn scan(&self) -> Result<(Vec<Decimal>, Vec<(f64, f64)>), Error> {
        let mut found: Vec<Decimal> = Vec::new();
        let mut unsure: Vec<(f64, f64)> = Vec::new();
        // With a part of simple interest the terms are no powers any more: only the slope is known.
        let levels = if self.simple { 1 } else { LEVELS };
        let mut left = vec![(0.0, HIGH), (LOW, 0.0)];
        while let Some((low, high)) = left.pop() {
            let mut level = 0;
            while level <= levels && self.can_be_nought(low, high, level) {
                level += 1;
            }
            self.walked(level as usize + 1)?;
            if level <= levels {
                if level > 0 {
                    self.resolve(low, high, level, &mut found, &mut unsure)?;
                }
                continue;
            }
            let (a, b) = (low.ln_1p(), high.ln_1p());
            if b - a < 1e-7 {
                match unsure.last_mut() {
                    Some(last) if last.1 == low => last.1 = high,
                    _ => unsure.push((low, high)),
                }
                continue;
            }
            let middle = ((a + b) / 2.0).exp_m1();
            left.push((middle, high));
            left.push((low, middle));
        }
        Ok((found, unsure))
    }

    /// The rates on a stretch where a derivative is never nought.
    fn resolve(
        &self,
        low: f64,
        high: f64,
        level: i32,
        found: &mut Vec<Decimal>,
        unsure: &mut Vec<(f64, f64)>,
    ) -> Result<(), Error> {
        let from = self.origin(low);
        let (first, last) = (Decimal::of_rough(low), Decimal::of_rough(high));
        // Where the derivative after this one is nought.
        let mut turns: Vec<Decimal> = Vec::new();
        for level in (0..level).rev() {
            let mut points = Vec::with_capacity(turns.len() + 2);
            points.push(first);
            points.append(&mut turns);
            points.push(last);
            let mut signs = Vec::with_capacity(points.len());
            for point in &points {
                signs.push((*point, self.sign(*point, level, from)?));
            }
            let mut before = None;
            for (at, two) in signs.windows(2).enumerate() {
                let [(a, x), (b, y)] = two else {
                    continue;
                };
                match (x.less, y.less) {
                    (None, _) if level > 0 => turns.push(*a),
                    // At the beginning of the stretch it only passes; at a turn it may touch and go back.
                    (None, _) if at == 0 && x.nought => found.push(*a),
                    // Another sign after it than before: it passes, however flat.
                    (None, Some(y)) if before == Some(!y) => found.push(*a),
                    (None, _) => unsure.push((a.rough(), a.rough())),
                    (Some(x), Some(y)) if x != y => {
                        let root = self.refine(a.rough(), b.rough(), level, from)?;
                        if level > 0 {
                            turns.push(root)
                        } else {
                            found.push(root)
                        }
                    }
                    _ => {}
                }
                before = x.less;
            }
            // The end is the beginning of the next stretch, unless there is none.
            if let Some((_, Sign { less: None, .. })) = signs.last() {
                if level > 0 {
                    turns.push(last);
                } else if high == HIGH {
                    found.push(last);
                }
            }
        }
        Ok(())
    }

    /// The root of a derivative between two rates at which it has different signs, with all digits.
    fn refine(&self, a: f64, b: f64, level: i32, from: f64) -> Result<Decimal, Error> {
        let (mut low, mut high) = (a.min(b), a.max(b));
        let falls = self.rough(low, level, from).0 > 0.0;
        let mut rate = low + (high - low) / 2.0;
        for _ in 0..200 {
            self.walked(1)?;
            let (sum, slope) = self.rough(rate, level, from);
            if sum == 0.0 {
                break;
            }
            if (sum > 0.0) == falls {
                low = rate;
            } else {
                high = rate;
            }
            // Newton's step, or the middle where that leads outside.
            let mut next = rate - sum / slope;
            if !(next > low && next < high) {
                next = low + (high - low) / 2.0;
            }
            let done = (next - rate).abs() <= 1e-15 * (1.0 + rate.abs());
            rate = next;
            if done {
                break;
            }
        }
        // From here with all digits: the slope is right to many of them, so each step adds as many.
        let (least, most) = (Decimal::of_rough(a.min(b)), Decimal::of_rough(a.max(b)));
        let mut near = Decimal::of_rough(rate);
        for _ in 0..12 {
            let (sum, _) = self.sum(near, level, from)?;
            let slope = self.rough(near.rough(), level, from).1;
            if sum.is_zero() || slope == 0.0 {
                break;
            }
            // Below nought `rough` sees the payments from the last one.
            let scale = if near.is_less() {
                (Decimal::ONE + near).raise(Decimal::of_rough(self.longest))
            } else {
                Decimal::ONE
            };
            let step = sum * scale / Decimal::of_rough(slope);
            near = (near - step).max(least).min(most);
            if step.abs() < Decimal::TINY * (Decimal::ONE + near.abs()) {
                break;
            }
        }
        near.sound()
    }
}
