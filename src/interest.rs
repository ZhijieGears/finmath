//! Interest for days, and one kind of rate made into another.

use jiff::civil::Date;

use crate::dates::between;
use crate::days::{DayCount, Span, count};
use crate::decimal::{Decimal, Digits, Rounding};
use crate::error::Error;
use crate::{MAX, sum, too_many};

/// A yearly rate and the first day it holds; it does so until the next one in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    /// From this day on.
    pub from: Date,
    /// 0.045 is 4.5 % a year.
    pub rate: Decimal,
}

/// An amount that bears interest, and the first day it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Balance {
    /// From this day on.
    pub from: Date,
    /// In the smallest unit.
    pub amount: i64,
}

/// Interest for days on which nothing changed: `base` × `rate` × `span`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The first day.
    pub from: Date,
    /// The day it ends, which is the first of the next one.
    pub to: Date,
    /// What bears the interest.
    pub base: i64,
    /// A year.
    pub rate: Decimal,
    /// The part of a year.
    pub span: Span,
    /// The interest, not rounded.
    pub interest: Decimal,
}

impl Piece {
    pub(crate) fn new(from: Date, to: Date, base: i64, rate: Decimal, span: Span) -> Self {
        Self {
            from,
            to,
            base,
            rate,
            span,
            interest: (Decimal::whole(base) * rate).times(span.over, span.under),
        }
    }
}

/// Where interest for days is rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Each {
    /// Once, all pieces together.
    Total(Rounding),
    /// Each piece by itself.
    Piece(Rounding),
    /// The interest of one day to so many digits of the smallest unit, then times the days; their sum to an amount.
    Day(Digits, Rounding),
}

/// What [`accrue`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accrued {
    /// All interest.
    pub interest: i64,
    /// Of what it is made.
    pub pieces: Vec<Piece>,
    /// Interest that was added to the balance, and when.
    pub added: Vec<Balance>,
}

/// The place of the rate that holds on this day.
pub(crate) fn holds(rates: &[Rate], day: Date) -> Option<usize> {
    rates
        .partition_point(|rate| rate.from <= day)
        .checked_sub(1)
}

/// Each later than the one before, and the first there from `start` on.
pub(crate) fn in_order(
    what: &'static str,
    start: Date,
    days: impl Iterator<Item = Date>,
) -> Result<(), Error> {
    let mut last = None;
    for (at, day) in days.enumerate() {
        if last.is_none() && day > start || last.is_some_and(|last| day <= last) {
            return Err(Error::BadEntry(what, at));
        }
        last = Some(day);
    }
    last.map(|_| ()).ok_or(Error::BadInput(what))
}

/// Interest from one day to another, on a balance and at a rate that may both change.
///
/// `compound`: the days on which the interest so far is added to the balance, in order, each after `from`; empty for simple interest. What is added is rounded, whatever `each` says. The days are cut wherever something changes, and each piece is counted by itself.
pub fn accrue(
    from: Date,
    to: Date,
    balances: &[Balance],
    rates: &[Rate],
    how: &DayCount,
    compound: &[Date],
    each: Each,
) -> Result<Accrued, Error> {
    too_many("balances", balances.len(), MAX)?;
    too_many("rates", rates.len(), MAX)?;
    too_many("compound", compound.len(), MAX)?;
    let rounding = match each {
        Each::Total(rounding) | Each::Piece(rounding) => rounding,
        Each::Day(digits, rounding) => {
            digits.check("each")?;
            rounding
        }
    };
    rounding.check("each")?;
    if to < from {
        return Err(Error::BadInput("to"));
    }
    in_order("balances", from, balances.iter().map(|b| b.from))?;
    in_order("rates", from, rates.iter().map(|r| r.from))?;
    if !compound.is_empty() {
        in_order("compound", to, compound.iter().copied())?;
        if let Some(at) = compound.iter().position(|day| *day <= from || *day > to) {
            return Err(Error::BadEntry("compound", at));
        }
    }

    let mut out = Accrued {
        interest: 0,
        pieces: Vec::new(),
        added: Vec::new(),
    };
    // Every day something changes. ACT/ACT by ISDA is cut at New Year, too: then a day has one worth in each piece.
    let mut cuts: Vec<Date> = balances.iter().map(|b| b.from).collect();
    cuts.extend(rates.iter().map(|r| r.from));
    cuts.extend(compound);
    if *how == DayCount::ActActIsda {
        cuts.extend((from.year() + 1..=to.year()).map(|year| Date::constant(year, 1, 1)));
    }
    cuts.retain(|day| *day > from && *day < to);
    cuts.push(to);
    cuts.sort_unstable();
    cuts.dedup();

    let (mut start, mut open) = (from, Decimal::ZERO);
    let mut added = 0_i64;
    let mut due = compound.iter().peekable();
    for end in cuts {
        if start < end {
            let place = balances.partition_point(|b| b.from <= start) - 1;
            let base = balances.get(place).map_or(0, |b| b.amount);
            let rate = holds(rates, start).and_then(|at| rates.get(at));
            let rate = rate.map_or(Decimal::ZERO, |r| r.rate);
            let base = base.checked_add(added).ok_or(Error::TooLarge)?;
            let mut piece = Piece::new(start, end, base, rate, count(start, end, how)?);
            match each {
                Each::Total(_) => {}
                Each::Piece(rounding) => {
                    piece.interest = Decimal::whole(piece.interest.money(rounding)?);
                }
                Each::Day(digits, _) if piece.span.days > 0 => {
                    let days = Decimal::whole(piece.span.days);
                    piece.interest = (piece.interest / days).round(digits)? * days;
                }
                Each::Day(..) => {}
            }
            open = open + piece.interest;
            out.pieces.push(piece);
        }
        if due.next_if(|day| **day == end).is_some() {
            let amount = open.money(rounding)?;
            out.interest = sum([out.interest, amount])?;
            added = sum([added, amount])?;
            out.added.push(Balance { from: end, amount });
            open = Decimal::ZERO;
        }
        start = end;
    }
    out.interest = sum([out.interest, open.money(rounding)?])?;
    Ok(out)
}

/// How a rate is quoted. All but [`Quote::Simple`] and [`Quote::Discount`] are for a year or part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quote {
    /// What a year really brings, interest on interest included.
    Effective,
    /// A year, added so many times: 12 % with 12 is 1 % each month.
    Nominal(u32),
    /// For one of so many periods in a year: 1 % with 12 is 1 % each month.
    Periodic(u32),
    /// A year, added at every moment.
    Continuous,
    /// A year, without interest on interest, over so many years.
    Simple(Decimal),
    /// A year, taken off what is paid back after so many years, as with bills.
    Discount(Decimal),
}

impl Quote {
    fn check(self, field: &'static str) -> Result<(), Error> {
        match self {
            Self::Nominal(0) | Self::Periodic(0) => Err(Error::BadInput(field)),
            Self::Simple(years) | Self::Discount(years) if !years.is_more() => {
                Err(Error::BadInput(field))
            }
            _ => Ok(()),
        }
    }
}

/// The rate that brings the same, quoted another way.
pub fn convert(rate: Decimal, from: Quote, to: Quote, digits: Digits) -> Result<Decimal, Error> {
    digits.check("digits")?;
    from.check("from")?;
    to.check("to")?;
    if from == to {
        return rate.round(digits);
    }
    let one = Decimal::ONE;
    let whole = |n: u32| Decimal::from(n);
    // What becomes of 1, and after how many years: only divided or raised where it has to be.
    let (grown, years) = match from {
        Quote::Effective => (one + rate, one),
        Quote::Nominal(n) => (one + rate / whole(n), one / whole(n)),
        Quote::Periodic(n) => (one + rate, one / whole(n)),
        Quote::Continuous => (rate.exp(), one),
        Quote::Simple(years) => (one + rate * years, years),
        Quote::Discount(years) => {
            let left = one - rate * years;
            if !left.is_more() && left.good() {
                return Err(Error::BadInput("rate"));
            }
            (one / left, years)
        }
    };
    if !grown.good() {
        return Err(Error::TooLarge);
    }
    if !grown.is_more() {
        // Everything or more is lost: no other rate says the same.
        return Err(Error::BadInput("rate"));
    }
    let after = |wanted: Decimal| {
        let times = (wanted / years).settled();
        match u32::try_from(times.money(crate::Way::HalfEven.to(1)).unwrap_or(-1)) {
            Ok(n) if Decimal::from(n) == times => grown.power(n),
            _ => grown.raise(times),
        }
    };
    let answer = match (from, to) {
        // The same periods: nothing is raised to a power.
        (Quote::Nominal(n), Quote::Periodic(m)) if n == m => rate / whole(n),
        (Quote::Periodic(n), Quote::Nominal(m)) if n == m => rate * whole(n),
        (_, Quote::Effective) => after(one) - one,
        (_, Quote::Nominal(n)) => (after(one / whole(n)) - one) * whole(n),
        (_, Quote::Periodic(n)) => after(one / whole(n)) - one,
        (_, Quote::Continuous) => grown.ln() / years,
        (_, Quote::Simple(wanted)) => (after(wanted) - one) / wanted,
        (_, Quote::Discount(wanted)) => (one - one / after(wanted)) / wanted,
    };
    answer.round(digits)
}

/// Days that lie between two events, for a part of a period.
pub(crate) fn part(from: Date, to: Date, period: (Date, Date), year: u32) -> Span {
    let days = between(from, to);
    Span {
        days,
        over: days,
        under: between(period.0, period.1) * i64::from(year),
    }
}
