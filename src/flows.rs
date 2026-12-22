//! What payments at different times are worth together, and the rate that makes them worth nought.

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Days.
    Days,
    /// So many weeks.
    Weeks(u32),
    /// Half months: 24 a year.
    HalfMonths,
    /// So many months.
    Months(u32),
    /// Years.
    Years,
}

/// How the time from the first payment to another is measured, and what the rate means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Time {
    /// By days, for a yearly effective rate. With [`DayCount::Act365`] it is the XIRR of spreadsheets.
    Days(DayCount),
    /// For the yearly cost of a credit (APR, TAEG, TAE, effektiver Jahreszins) as in Directives 2008/48/EC and (EU) 2023/2225: whole weeks (1/52), months (1/12) or years back from each payment, then the days left / 365 or 366, whichever the year that ends with them has. `Unit::Weeks(1)`, `Unit::Months(1)` or `Unit::Years`.
    Eu(Unit),
    /// For the annual percentage rate by the actuarial method of Regulation Z, Appendix J, of the United States: whole unit-periods back from each payment, and simple interest for the part that is left. The rate is that of a unit-period times those in a year. Up to `Unit::Months(11)`, or `Unit::Years`.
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
        match self {
            Self::Eu(Unit::Weeks(1) | Unit::Months(1) | Unit::Years) | Self::Days(_) => span(1, 1),
            Self::Us(Unit::Days) => span(365, 1),
            Self::Us(Unit::Weeks(n @ 1..=52)) => span(52, i64::from(*n)),
            Self::Us(Unit::HalfMonths) => span(24, 1),
            Self::Us(Unit::Months(n @ 1..=11)) => span(12, i64::from(*n)),
            Self::Us(Unit::Years) => span(1, 1),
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
        let back = |months: i64| -> Result<(i64, Date), Error> {
            let gap = i64::from(date.year() - first.year()) * 12 + i64::from(date.month())
                - i64::from(first.month());
            let mut n = gap / months;
            loop {
                let day = months_later(date, -n * months, last_or(date))?;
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
                    Unit::Months(_) => back(1).map(|(n, day)| (n, 12, day))?,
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
                    Unit::Months(1) => {
                        let (n, day) = back(1)?;
                        (n, between(first, day), 30)
                    }
                    Unit::HalfMonths | Unit::Months(_) => {
                        let long = if let Unit::Months(n) = unit {
                            i64::from(*n) * 30
                        } else {
                            15
                        };
                        let (n, day) = back(1)?;
                        let all = n * 30 + between(first, day);
                        (all / long, all % long, long)
                    }
                    Unit::Years => {
                        let (n, day) = back(12)?;
                        let mut months = 0;
                        while months_later(day, -months, last_or(date))? > first {
                            months += 1;
                        }
                        if months_later(day, -months, last_or(date))? == first {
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

/// The day of the month to count months with: the last stays the last.
fn last_or(date: Date) -> i8 {
    if date.day() == date.days_in_month() {
        31
    } else {
        date.day()
    }
}

/// How far a payment is from the first one, in years or units.
#[derive(Clone, Copy)]
struct Distance {
    time: Span,
    simple: Span,
}

/// A payment and what it is worth on the day of the first one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// The yearly rates at which payments are worth nought, in any order of days: XIRR, or the yearly cost of a loan (APR), as [`Time`] says.
pub fn xirr(flows: &[Flow], time: &Time, digits: Digits) -> Result<Rates, Error> {
    let units = time.units()?;
    let units = Decimal::whole(units.over) / Decimal::whole(units.under);
    Search::new(&dated(flows, time)?, units)?.rates(digits)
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
}

impl Powers {
    fn new(base: Decimal) -> Self {
        Self {
            base,
            root: (1, Decimal::ONE / base),
        }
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
        if distance.simple.over > 0 {
            let part = rate.times(distance.simple.over, distance.simple.under);
            all = all / (Decimal::ONE + part);
        }
        all
    }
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
/// Parts the range is cut into, at most.
const PARTS: usize = 20_000;

/// A payment as it is searched with: its time in years or units, and the part with simple interest.
struct Term {
    amount: f64,
    time: f64,
    simple: f64,
}

/// Finds every rate there is.
///
/// Each payment alone is worth less the higher the rate, so between two rates the sum is bounded by what the payments are worth at both ends. A stretch in which these bounds leave out nought has no rate; one in which those of the slope do has one at most, and the signs at its ends say whether. Everything else is halved, until it is too narrow. This is done with floating point numbers and a margin for their errors; the signs and the rates themselves are found with all digits.
struct Search {
    flows: Vec<(i64, Distance)>,
    terms: Vec<Term>,
    units: Decimal,
    longest: f64,
    /// Changes of the sign from one payment to the next.
    changes: usize,
    simple: bool,
}

/// Bounds of the sum and of its slope on a stretch.
struct Bounds {
    sum: (f64, f64),
    slope: (f64, f64),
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
            longest: terms.iter().map(|term| term.time).fold(0.0, f64::max),
            simple: terms.iter().any(|term| term.simple > 0.0),
            flows: all,
            terms,
            units,
            changes,
        })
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

    /// The sum and its slope at a rate; below nought as seen from the last payment, which keeps them in range.
    fn rough(&self, rate: f64) -> (f64, f64) {
        let grown = rate.ln_1p();
        // Below nought the payments that are far away are worth most: seen from the last one.
        let from = if rate < 0.0 { self.longest } else { 0.0 };
        let (mut sum, mut slope) = (0.0, 0.0);
        for term in &self.terms {
            let part = 1.0 + term.simple * rate;
            let worth = term.amount * ((from - term.time) * grown).exp() / part;
            sum += worth;
            slope -= worth * (term.time / (1.0 + rate) + term.simple / part);
        }
        (sum, slope)
    }

    /// The sum with all digits.
    fn sum(&self, rate: Decimal) -> Decimal {
        let mut powers = Powers::new(Decimal::ONE + rate);
        self.flows
            .iter()
            .fold(Decimal::ZERO, |sum, (amount, distance)| {
                sum + Decimal::whole(*amount) * powers.factor(distance, rate)
            })
    }

    /// The one rate there is if the sign changes once.
    fn only(&self) -> Result<Option<Decimal>, Error> {
        let sign = |rate: f64| self.rough(rate).0 > 0.0;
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
                return self.refine(near, *far).map(Some);
            }
            near = *far;
        }
        // Exactly at the end, or beyond it.
        let end = Decimal::of_rough(near);
        Ok(self.sum(end).is_zero().then_some(end))
    }

    fn bounds(&self, low: f64, high: f64) -> Bounds {
        let from = if high <= 0.0 { self.longest } else { 0.0 };
        let (a, b) = (low.ln_1p(), high.ln_1p());
        let mut out = Bounds {
            sum: (0.0, 0.0),
            slope: (0.0, 0.0),
        };
        let (mut size, mut steep) = (0.0, 0.0);
        let add = |to: &mut (f64, f64), amount: f64, least: f64, most: f64| {
            let (x, y) = (amount * least, amount * most);
            to.0 += x.min(y);
            to.1 += x.max(y);
        };
        for term in &self.terms {
            let power = from - term.time;
            let part = |rate: f64| 1.0 + term.simple * rate;
            // Grows with the rate if `power` is above nought, else shrinks; the simple part always shrinks.
            let (x, y) = ((power * a).exp(), (power * b).exp());
            let (least, most) = (x.min(y) / part(high), x.max(y) / part(low));
            add(&mut out.sum, term.amount, least, most);
            size += term.amount.abs() * most;
            // The slope by the logarithm of 1 + rate.
            let bend = |rate: f64| term.simple * (1.0 + rate) / part(rate);
            let (first, last) = (power - bend(high), power - bend(low));
            let all = [least * first, least * last, most * first, most * last];
            let least = all.iter().copied().fold(f64::INFINITY, f64::min);
            let most = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            add(&mut out.slope, term.amount, least, most);
            steep += term.amount.abs() * most.abs().max(least.abs());
        }
        // What floating point numbers may be wrong by: each term by its power, which errs by the exponent, and the sum.
        let error = f64::EPSILON
            * (8.0 + self.terms.len() as f64 + 4.0 * self.longest * a.abs().max(b.abs()));
        out.sum.0 -= size * error;
        out.sum.1 += size * error;
        out.slope.0 -= steep * error;
        out.slope.1 += steep * error;
        out
    }

    /// Every rate, and the stretches where it cannot be told.
    #[allow(clippy::type_complexity, reason = "used once")]
    fn scan(&self) -> Result<(Vec<Decimal>, Vec<(f64, f64)>), Error> {
        let outside = |(low, high): (f64, f64)| low > 0.0 || high < 0.0;
        let mut found: Vec<Decimal> = Vec::new();
        let mut unsure: Vec<(f64, f64)> = Vec::new();
        let mut left = vec![(0.0, HIGH), (LOW, 0.0)];
        let mut parts = 0;
        while let Some((low, high)) = left.pop() {
            parts += 1;
            too_many("steps", parts * self.terms.len(), MAX_STEPS)?;
            let bounds = self.bounds(low, high);
            if outside(bounds.sum) {
                continue;
            }
            if outside(bounds.slope) {
                let (first, last) = (Decimal::of_rough(low), Decimal::of_rough(high));
                let (a, b) = (self.sum(first), self.sum(last));
                if b.is_zero() {
                    // The next stretch begins with it.
                    if high == HIGH {
                        found.push(last);
                    }
                } else if a.is_zero() {
                    found.push(first);
                } else if a.is_less() != b.is_less() {
                    found.push(self.refine(low, high)?);
                }
                continue;
            }
            let (a, b) = (low.ln_1p(), high.ln_1p());
            if b - a < 1e-7 || parts > PARTS {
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

    /// The rate between two at which the sum has different signs, with all digits.
    fn refine(&self, a: f64, b: f64) -> Result<Decimal, Error> {
        let (mut low, mut high) = (a.min(b), a.max(b));
        let falls = self.rough(low).0 > 0.0;
        let mut rate = low + (high - low) / 2.0;
        for _ in 0..200 {
            let (sum, slope) = self.rough(rate);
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
            if done || next <= low && next >= high {
                break;
            }
        }
        // From here with all digits: the slope is right to 10 digits at least, so each step adds as many.
        let mut near = Decimal::of_rough(rate);
        for _ in 0..12 {
            let sum = self.sum(near);
            let slope = self.rough(near.rough()).1;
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
            near = near - step;
            if step.abs() < Decimal::TINY * (Decimal::ONE + near.abs()) {
                break;
            }
        }
        near.sound()
    }
}
