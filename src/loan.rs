//! Repayment plans.

use jiff::civil::Date;

use crate::dates::{Step, alike, between, dates, fits};
use crate::days::{DayCount, Span, count};
use crate::decimal::{Decimal, Rounding};
use crate::error::Error;
use crate::flows::Flow;
use crate::interest::{Piece, Rate, holds, in_order, part};
use crate::{MAX, MAX_STEPS, net, sum, too_many};

/// When instalments are due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Due {
    /// On the first day, and each a step after the one before.
    Every {
        /// The first instalment, after the start of the loan.
        first: Date,
        /// From one to the next.
        step: Step,
        /// How many.
        count: usize,
    },
    /// On these days, in order. For dates moved by holidays, or in no order of steps.
    On(Vec<Date>),
}

/// How the interest of a period is reckoned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Interest {
    /// Every period has the same part of a year, however many days it has.
    Periods {
        /// How many make a year: 12 for months. It has to go with the dates: [`Step::Months`] with 12 / `year` months, or days that make 360 to 366 with it; the days of [`Due::On`] about as far apart.
        year: u32,
        /// What becomes of a period that is not whole.
        broken: Broken,
    },
    /// By the days of each period.
    Days(DayCount),
    /// On all that was lent, until the end, however much of it is repaid: a flat rate. All of it is known from the beginning, and the last instalment takes what is left over by rounding.
    ///
    /// With one rate, without pauses, and with [`Extra::All`] as the only event; not with [`Kind::AtEnd`], [`Kind::Own`] or another [`Instalment`] than [`Instalment::Exact`].
    Flat {
        /// How many periods make a year, as with [`Interest::Periods`].
        year: u32,
        /// How long a first period counts that is not whole.
        broken: Broken,
        /// How much of it belongs to each period, and so how much is saved by repaying early.
        spread: Spread,
    },
}

/// How a period is reckoned that is not a whole one: a first one that is longer or shorter than the others, or a part of one, because a rate changes or something is repaid within.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Broken {
    /// The first counts as a whole one, whether it has 18 days or 49. A part counts by its share of the days of its period.
    Whole,
    /// The first counts by its share of a whole one: with instalments at the end of each month, 18 days before the end of February are 18 / 28 of a month. If it is longer, it is whole ones back from the first instalment, and its share of the one before. A part as with `Whole`. Not with [`Due::On`], which does not say how long a whole one is.
    Share,
    /// The first and every part by their days. With [`Due::On`] the first is never a whole one.
    Days(DayCount),
}

/// How flat interest is shared out over the periods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spread {
    /// The same for each.
    Even,
    /// By the sum of the digits, the "rule of 78": with 3 periods 3/6, 2/6, 1/6.
    Digits,
}

/// What is paid each time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The same amount each time, interest and principal together.
    Equal(Instalment),
    /// The same principal each time, and the interest with it.
    EqualPrincipal,
    /// The interest each time, the principal with the last.
    InterestOnly,
    /// Nothing until the last day.
    AtEnd {
        /// Interest is added to the principal at each due date and bears interest itself.
        compound: bool,
    },
    /// What was agreed, one for each due date; the last has to be [`Own::Rest`].
    Own(Vec<Own>),
}

/// How the instalment of [`Kind::Equal`] is found. It is rounded, and the last one takes what is left over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instalment {
    /// The one that repays all with the interest as it is reckoned, odd periods, days and pauses included.
    Exact,
    /// The usual formula, as if all periods were whole ones of which so many make a year.
    Standard {
        /// 12 for months.
        year: u32,
    },
    /// This one.
    Given(i64),
}

/// One instalment of a plan that was agreed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Own {
    /// So much in all, interest first.
    Payment(i64),
    /// So much principal, and the interest with it.
    Principal(i64),
    /// Everything that is left.
    Rest,
}

/// What happens to the plan when the rate changes, something is repaid early, or more is lent.
///
/// It counts for [`Kind::Equal`] and [`Kind::EqualPrincipal`]; the others have nothing to be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Adjust {
    /// The instalment is found anew, the end stays.
    Instalment,
    /// The instalment stays; there are fewer of them, or more.
    Term,
    /// Both stay; the last instalment takes the difference.
    Last,
}

/// From when a new rate counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum When {
    /// From its day on, within a period too.
    Day,
    /// From the first period that begins on that day or later.
    Next,
}

/// What a new rate does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RateChange {
    /// From when it counts.
    pub when: When,
    /// What becomes of the plan, from the first period on that begins with the new rate.
    pub then: Adjust,
}

/// Instalments that are not paid, or only the interest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pause {
    /// The first of them, counted from 1.
    pub first: usize,
    /// The last of them; not the last of the loan.
    pub last: usize,
    /// What becomes of the interest.
    pub interest: Paused,
}

/// What becomes of the interest in a pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Paused {
    /// It is paid, only the principal is not.
    Paid,
    /// It is added to the principal and bears interest.
    Added,
    /// It waits without bearing interest, and is paid on top of the first instalment after the pause.
    Later,
    /// There is none.
    Free,
}

/// Something that is paid or lent besides the instalments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// The day; on a due date it comes after the instalment.
    pub date: Date,
    /// How much.
    pub amount: Extra,
    /// What becomes of the plan.
    pub then: Adjust,
}

/// What is repaid early, or lent later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Extra {
    /// So much principal; the interest up to that day is paid with the next instalment, and is in [`LoanRow::accrued`] until then.
    Principal(i64),
    /// So much in all: the interest up to that day first, then principal.
    Payment(i64),
    /// All that is owed, interest up to that day included.
    All,
    /// So much more is lent: a loan that is paid out in parts. The interest goes on until the next instalment.
    Lent(i64),
}

/// What is lent and how it is repaid.
#[derive(Clone, Debug, PartialEq)]
pub struct Loan {
    /// What is bought, or lent.
    pub price: i64,
    /// What is paid at once, and not lent; 0 if nothing is.
    pub down: i64,
    /// The day it is paid out.
    pub start: Date,
    /// When instalments are due.
    pub due: Due,
    /// The rates in order, the first from the start or before; one if it never changes.
    pub rates: Vec<Rate>,
    /// What a new rate does; needed if there are several.
    pub change: Option<RateChange>,
    /// How interest is reckoned.
    pub interest: Interest,
    /// What is paid each time.
    pub kind: Kind,
    /// Principal that is left for the last instalment, on top of it; 0 for none. Only with [`Kind::Equal`] and [`Kind::EqualPrincipal`].
    pub balloon: i64,
    /// In order, none within another.
    pub pauses: Vec<Pause>,
    /// What is repaid early or lent later, in order of their dates.
    pub events: Vec<Event>,
    /// For the interest of each row.
    pub round_interest: Rounding,
    /// For the instalment, or the equal part of the principal.
    pub round_instalment: Rounding,
}

/// What a row of a [`Plan`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowKind {
    /// An instalment.
    Instalment,
    /// One in a pause.
    Paused,
    /// Something repaid early.
    Early,
    /// Something more was lent.
    Lent,
}

/// A row of a [`Plan`].
#[derive(Clone, Debug, PartialEq)]
pub struct LoanRow {
    /// Which instalment, from 1 on. What is repaid early or lent later has the number of the next one.
    pub number: usize,
    /// What it is.
    pub kind: RowKind,
    /// When it is paid.
    pub date: Date,
    /// The principal before.
    pub opening: i64,
    /// Of what the interest is made.
    pub pieces: Vec<Piece>,
    /// All pieces, not rounded.
    pub exact: Decimal,
    /// The interest for this row.
    pub interest: i64,
    /// What is paid; below nought if it is lent. Without `principal` it is the interest paid, with what was waiting.
    pub payment: i64,
    /// The part of the payment that repays principal; below nought if more is lent.
    pub principal: i64,
    /// Interest that was added to the principal instead of being paid.
    pub added: i64,
    /// Interest that is still to be paid, and bears none.
    pub waiting: i64,
    /// Interest of this period up to the day of an [`Event`] that did not pay it: the next instalment does. It is owed besides `closing` and `waiting` if the plan is ended here.
    pub accrued: i64,
    /// The principal after: `opening` + `added` − `principal`.
    pub closing: i64,
}

/// An instalment, or an equal part of the principal, that was reckoned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The first instalment it is for.
    pub number: usize,
    /// What came out.
    pub exact: Decimal,
    /// The same, rounded.
    pub amount: i64,
}

/// What [`plan`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// What was lent on the first day.
    pub first: i64,
    /// What was lent in all: the price less what was paid at once, and what was lent later.
    pub lent: i64,
    /// Every payment.
    pub rows: Vec<LoanRow>,
    /// Each time the instalment was reckoned; empty if there is none to be.
    pub levels: Vec<Level>,
    /// All interest.
    pub interest: i64,
    /// All that is paid, without what was paid at once.
    pub paid: i64,
}

impl Plan {
    /// What was lent, below nought, and every payment, for [`xirr`](crate::xirr). Add fees yourself.
    pub fn flows(&self, start: Date) -> Vec<Flow> {
        let lent = Flow {
            date: start,
            amount: -self.first,
        };
        let paid = self.rows.iter().filter(|row| row.payment != 0);
        std::iter::once(lent)
            .chain(paid.map(|row| Flow {
                date: row.date,
                amount: row.payment,
            }))
            .collect()
    }
}

/// Makes the plan of a loan.
pub fn plan(loan: &Loan) -> Result<Plan, Error> {
    let mut run = Run::new(loan)?;
    let mut row = 0;
    while run.period(row)? {
        row += 1;
    }
    if run.early < loan.events.len() {
        // After everything was repaid.
        return Err(Error::BadEntry("events", run.early));
    }
    let rows = run.rows;
    Ok(Plan {
        first: run.lent,
        lent: sum([run.lent, sum(rows.iter().map(|row| (-row.payment).max(0)))?])?,
        interest: sum(rows.iter().map(|row| row.interest))?,
        paid: sum(rows.iter().map(|row| row.payment.max(0)))?,
        rows,
        levels: run.levels,
    })
}

struct Run<'a> {
    loan: &'a Loan,
    lent: i64,
    due: Vec<Date>,
    /// The part of a year each whole period is.
    spans: Vec<Span>,
    rows: Vec<LoanRow>,
    levels: Vec<Level>,
    balance: i64,
    waiting: i64,
    balloon: i64,
    /// The instalment, or the equal part of the principal, and the rate it was found with.
    level: Option<(i64, Decimal)>,
    /// How many instalments; none if it goes on until all is repaid.
    end: Option<usize>,
    /// Whether interest was added in a pause that the instalment does not know of yet.
    grown: bool,
    /// The next one of the events.
    early: usize,
    steps: usize,
}

/// A part of a year in its shortest form.
fn short(over: i64, under: i64) -> Span {
    let (mut a, mut b) = (over, under);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Span {
        days: 0,
        over: over / a.max(1),
        under: under / a.max(1),
    }
}

/// The part of a year from one day to another, by their share of the periods that go through `on`, of which so many make a year.
fn shared(from: Date, to: Date, on: Date, step: Step, year: u32) -> Result<Span, Error> {
    match step {
        Step::Months { months, day } => {
            let how = DayCount::ActActIcma {
                coupon: on,
                months,
                day,
            };
            count(from, to, &how)
        }
        Step::Days(days) => {
            let gone = between(from, to);
            Ok(Span {
                days: gone,
                over: gone,
                under: i64::from(days) * i64::from(year),
            })
        }
    }
}

/// The interest within a period so far.
struct Open {
    pieces: Vec<Piece>,
    exact: Decimal,
}

impl<'a> Run<'a> {
    fn new(loan: &'a Loan) -> Result<Self, Error> {
        let lent = loan.price.checked_sub(loan.down).ok_or(Error::TooLarge)?;
        if loan.price <= 0 {
            return Err(Error::BadInput("price"));
        }
        if loan.down < 0 || lent <= 0 {
            return Err(Error::BadInput("down"));
        }
        loan.round_interest.check("round_interest")?;
        loan.round_instalment.check("round_instalment")?;
        let due = match &loan.due {
            Due::Every { first, step, count } => dates(*first, *step, *count)?,
            Due::On(days) => {
                too_many("due", days.len(), MAX)?;
                days.clone()
            }
        };
        let mut last = loan.start;
        for (at, day) in due.iter().enumerate() {
            if *day <= last {
                return Err(Error::BadEntry("due", at));
            }
            last = *day;
        }
        if due.is_empty() {
            return Err(Error::BadInput("due"));
        }
        too_many("rates", loan.rates.len(), MAX)?;
        in_order("rates", loan.start, loan.rates.iter().map(|rate| rate.from))?;
        if let Some(at) = loan.rates.iter().position(|rate| rate.rate.is_less()) {
            return Err(Error::BadEntry("rates", at));
        }
        if loan.rates.len() > 1 && loan.change.is_none() {
            return Err(Error::BadInput("change"));
        }
        // Whether so many periods a year go with the dates.
        let goes = |year: u32, field: &'static str| match &loan.due {
            Due::Every { step, .. } if !fits(*step, year) => Err(Error::BadInput(field)),
            Due::Every { .. } => Ok(()),
            Due::On(_) if year == 0 => Err(Error::BadInput(field)),
            Due::On(days) => {
                let odd = |two: &[Date]| !matches!(two, [a, b] if alike(*a, *b, year));
                match days.windows(2).position(odd) {
                    Some(at) => Err(Error::BadEntry("due", at + 1)),
                    None => Ok(()),
                }
            }
        };
        if let Interest::Periods { year, broken } | Interest::Flat { year, broken, .. } =
            &loan.interest
        {
            goes(*year, "interest")?;
            if *broken == Broken::Share && matches!(loan.due, Due::On(_)) {
                return Err(Error::BadInput("interest"));
            }
        }
        if let Kind::Equal(Instalment::Standard { year }) = loan.kind {
            goes(year, "kind")?;
        }
        match loan.interest {
            Interest::Flat { .. } => {
                let kind = matches!(
                    loan.kind,
                    Kind::Equal(Instalment::Exact) | Kind::EqualPrincipal | Kind::InterestOnly
                );
                let events = loan.events.iter().all(|one| one.amount == Extra::All);
                if !kind || !events || loan.rates.len() > 1 || !loan.pauses.is_empty() {
                    return Err(Error::BadInput("interest"));
                }
            }
            _ => {}
        }
        let levels = matches!(loan.kind, Kind::Equal(_) | Kind::EqualPrincipal);
        if loan.balloon < 0 || loan.balloon >= lent || loan.balloon > 0 && !levels {
            return Err(Error::BadInput("balloon"));
        }
        if let Kind::Equal(Instalment::Given(..=0)) = loan.kind {
            return Err(Error::BadInput("kind"));
        }
        let given = matches!(loan.kind, Kind::Equal(Instalment::Given(_)));
        let anew = |then| given && then == Adjust::Instalment;
        if loan.rates.len() > 1 && loan.change.is_some_and(|change| anew(change.then)) {
            return Err(Error::BadInput("change"));
        }
        if let Kind::Own(own) = &loan.kind {
            if own.len() != due.len() {
                return Err(Error::BadInput("kind"));
            }
            for (at, one) in own.iter().enumerate() {
                let last = at + 1 == own.len();
                let fits = match one {
                    Own::Payment(amount) | Own::Principal(amount) => !last && *amount >= 0,
                    Own::Rest => last,
                };
                if !fits {
                    return Err(Error::BadEntry("kind", at));
                }
            }
        }
        if !loan.pauses.is_empty() && matches!(loan.kind, Kind::Own(_) | Kind::AtEnd { .. }) {
            return Err(Error::BadInput("pauses"));
        }
        let mut last = 0;
        for (at, pause) in loan.pauses.iter().enumerate() {
            if pause.first <= last || pause.last < pause.first || pause.last >= due.len() {
                return Err(Error::BadEntry("pauses", at));
            }
            last = pause.last;
        }
        too_many("events", loan.events.len(), MAX)?;
        let mut last = loan.start;
        for (at, early) in loan.events.iter().enumerate() {
            let none = matches!(
                early.amount,
                Extra::Principal(..=0) | Extra::Payment(..=0) | Extra::Lent(..=0)
            );
            if early.date < last || none || anew(early.then) {
                return Err(Error::BadEntry("events", at));
            }
            last = early.date;
        }
        let end = Some(due.len());
        let mut run = Self {
            loan,
            lent,
            spans: Vec::with_capacity(due.len()),
            rows: Vec::with_capacity(due.len() + loan.events.len()),
            due,
            levels: Vec::new(),
            balance: lent,
            waiting: 0,
            balloon: loan.balloon,
            level: None,
            end,
            grown: false,
            early: 0,
            steps: 0,
        };
        for row in 0..run.due.len() {
            let span = run.whole(row)?;
            run.spans.push(span);
        }
        Ok(run)
    }

    /// From when to when a period goes.
    fn bounds(&self, row: usize) -> (Date, Date) {
        let day = |at: usize| self.due.get(at).copied().unwrap_or(self.loan.start);
        let from = row.checked_sub(1).map_or(self.loan.start, day);
        (from, day(row))
    }

    /// The part of a year a period is if nothing happens in it.
    fn whole(&self, row: usize) -> Result<Span, Error> {
        let (from, to) = self.bounds(row);
        match &self.loan.interest {
            Interest::Days(how) => count(from, to, how),
            Interest::Periods { year, broken } => self.regular(row, *year, broken),
            Interest::Flat {
                year,
                broken,
                spread: Spread::Even,
            } => self.regular(row, *year, broken),
            Interest::Flat { .. } => {
                // Of all the years there are, this digit of all: 2 × digit / (count × (count + 1)).
                let count = self.due.len() as i64;
                let (over, under) = self.years()?;
                let whole = (2 * (count - row as i64)).checked_mul(over);
                let all = (count * (count + 1)).checked_mul(under);
                let (Some(over), Some(under)) = (whole, all) else {
                    return Err(Error::TooLarge);
                };
                Ok(Span {
                    days: between(from, to),
                    ..short(over, under)
                })
            }
        }
    }

    /// The part of a year a period is of which so many make one, with the first as `broken` says.
    fn regular(&self, row: usize, year: u32, broken: &Broken) -> Result<Span, Error> {
        let (from, to) = self.bounds(row);
        let whole = Span {
            days: between(from, to),
            over: 1,
            under: i64::from(year),
        };
        if row > 0 || *broken == Broken::Whole {
            return Ok(whole);
        }
        let step = match &self.loan.due {
            Due::Every { first, step, .. } if step.at(*first, -1)? == from => return Ok(whole),
            Due::Every { step, .. } => Some(*step),
            Due::On(_) => None,
        };
        match (broken, step) {
            (Broken::Days(how), _) => count(from, to, how),
            (_, Some(step)) => shared(from, to, to, step, year),
            _ => Err(Error::BadInput("interest")),
        }
    }

    /// What was lent at first if the rate is a flat one.
    fn flat(&self) -> Option<i64> {
        matches!(self.loan.interest, Interest::Flat { .. }).then_some(self.lent)
    }

    /// The years a flat rate is for, from the first period to the last.
    fn years(&self) -> Result<(i64, i64), Error> {
        let Interest::Flat { year, broken, .. } = &self.loan.interest else {
            return Ok((0, 1));
        };
        let first = self.regular(0, *year, broken)?;
        let (year, more) = (i64::from(*year), self.due.len() as i64 - 1);
        if first.over == 1 && first.under == year {
            return Ok((more + 1, year));
        }
        let over = first.over.checked_mul(year);
        let over = over.and_then(|over| over.checked_add(first.under.checked_mul(more)?));
        let under = first.under.checked_mul(year);
        let all = short(over.ok_or(Error::TooLarge)?, under.ok_or(Error::TooLarge)?);
        Ok((all.over, all.under))
    }

    /// All flat interest, from the first period to the last.
    fn all_flat(&self, lent: i64, rate: Decimal) -> Result<Decimal, Error> {
        let (over, under) = self.years()?;
        Ok((Decimal::whole(lent) * rate).times(over, under))
    }

    /// The part of a year between two days of a period.
    fn share(&self, row: usize, from: Date, to: Date) -> Result<Span, Error> {
        let bounds = self.bounds(row);
        if (from, to) == bounds {
            return self.spans.get(row).copied().ok_or(Error::TooLarge);
        }
        match (&self.loan.interest, &self.loan.due) {
            (
                Interest::Days(how)
                | Interest::Periods {
                    broken: Broken::Days(how),
                    ..
                },
                _,
            ) => count(from, to, how),
            (
                Interest::Periods {
                    year,
                    broken: Broken::Share,
                },
                Due::Every { first, step, .. },
            ) if row == 0 => shared(from, to, *first, *step, *year),
            (Interest::Periods { year, .. }, _) => Ok(part(from, to, bounds, *year)),
            (Interest::Flat { .. }, _) => {
                let whole = self.spans.get(row).copied().ok_or(Error::TooLarge)?;
                let days = between(from, to);
                let over = whole.over.checked_mul(days);
                let under = whole.under.checked_mul(between(bounds.0, bounds.1));
                let (Some(over), Some(under)) = (over, under) else {
                    return Err(Error::TooLarge);
                };
                Ok(Span { days, over, under })
            }
        }
    }

    fn rate(&self, day: Date) -> Decimal {
        let at = holds(&self.loan.rates, day);
        let rate = at.and_then(|at| self.loan.rates.get(at));
        rate.map_or(Decimal::ZERO, |rate| rate.rate)
    }

    fn paused(&self, row: usize) -> Option<Paused> {
        let number = row + 1;
        let at = self
            .loan
            .pauses
            .partition_point(|pause| pause.last < number);
        let pause = self.loan.pauses.get(at)?;
        (pause.first <= number).then_some(pause.interest)
    }

    /// 1 and the interest on it for a whole period.
    fn growth(&self, row: usize, rate: Decimal) -> Decimal {
        // Periods that are not there yet are as long as the last one.
        let span = self.spans.get(row).or(self.spans.last());
        span.map_or(Decimal::ONE, |span| {
            Decimal::ONE + rate.times(span.over, span.under)
        })
    }

    /// Finds the instalment, or the equal part of the principal, from this row on. `grown`: the balance with all interest at the end of this row.
    fn find(&mut self, row: usize, rate: Decimal, grown: Decimal) -> Result<(), Error> {
        let (amount, exact) = match self.loan.kind {
            Kind::Equal(Instalment::Given(amount)) => {
                self.level = Some((amount, rate));
                return Ok(());
            }
            Kind::Equal(_) if self.flat().is_some() => {
                let all = self.all_flat(self.lent, rate)?;
                let owed = Decimal::whole(self.lent - self.balloon) + all;
                let exact = owed / Decimal::whole(self.due.len() as i64);
                (exact.money(self.loan.round_instalment)?, exact)
            }
            Kind::Equal(instalment) => {
                let end = self.last_row(row, grown, rate)?;
                let exact = match instalment {
                    Instalment::Standard { year } => self.standard(row, end, rate, grown, year)?,
                    _ => self.exact(row, end, rate, grown)?,
                };
                (exact.money(self.loan.round_instalment)?, exact)
            }
            Kind::EqualPrincipal => {
                let end = self.last_row(row, grown, rate)?;
                let (balance, rows) = self.ahead(row, end, rate, grown)?;
                let exact = (balance - Decimal::whole(self.balloon)) / rows;
                (exact.money(self.loan.round_instalment)?, exact)
            }
            _ => return Ok(()),
        };
        self.level = Some((amount, rate));
        self.grown = false;
        self.levels.push(Level {
            number: row + 1,
            exact,
            amount,
        });
        Ok(())
    }

    fn walked(&mut self, rows: usize) -> Result<(), Error> {
        self.steps += rows;
        too_many("steps", self.steps, MAX_STEPS)
    }

    /// How many instalments there are in all: known, or as many as the one that was paid so far needs.
    fn last_row(&mut self, row: usize, grown: Decimal, rate: Decimal) -> Result<usize, Error> {
        if let Some(end) = self.end {
            return Ok(end);
        }
        let level = self
            .level
            .map_or(Decimal::ZERO, |level| Decimal::whole(level.0));
        let balloon = Decimal::whole(self.balloon);
        let equal = self.loan.kind == Kind::EqualPrincipal;
        let grows = |run: &Self, at| !equal && matches!(run.paused(at), None | Some(Paused::Added));
        let mut left = if grows(self, row) {
            grown
        } else {
            Decimal::whole(self.balance)
        };
        // `left` is what is owed at the end of the row `at`, before anything is paid.
        let mut at = row;
        loop {
            let before = left;
            let paid = self.paused(at).is_none();
            if paid {
                left = left - level;
                if left <= balloon {
                    break;
                }
            }
            at += 1;
            too_many("rows", at + 1, MAX)?;
            if grows(self, at) {
                left = left * self.growth(at, rate);
            }
            if !left.good() {
                return Err(Error::TooLarge);
            }
            if paid && left >= before {
                return Err(Error::NotRepaid(at));
            }
        }
        let end = at + 1;
        self.walked(end - row)?;
        while self.due.len() < end {
            self.extend()?;
        }
        self.end = Some(end);
        Ok(end)
    }

    /// The balance at the first instalment that is not in a pause, and how many of those there are.
    fn ahead(
        &mut self,
        row: usize,
        end: usize,
        rate: Decimal,
        grown: Decimal,
    ) -> Result<(Decimal, Decimal), Error> {
        self.walked(end - row)?;
        let mut balance = Decimal::whole(self.balance);
        let mut first = row;
        while let Some(pause) = self.paused(first).filter(|_| first < end) {
            if pause == Paused::Added {
                balance = if first == row {
                    grown
                } else {
                    balance * self.growth(first, rate)
                };
            }
            first += 1;
        }
        let rows = (first..end).filter(|row| self.paused(*row).is_none());
        let rows = rows.count() as i64;
        if rows == 0 {
            return Err(Error::NotRepaid(end));
        }
        Ok((balance, Decimal::whole(rows)))
    }

    fn standard(
        &mut self,
        row: usize,
        end: usize,
        rate: Decimal,
        grown: Decimal,
        year: u32,
    ) -> Result<Decimal, Error> {
        let (balance, rows) = self.ahead(row, end, rate, grown)?;
        let balloon = Decimal::whole(self.balloon);
        if rate.is_zero() {
            return Ok((balance - balloon) / rows);
        }
        let i = rate / Decimal::from(year);
        let n = rows.money(crate::Way::HalfEven.to(1))? as u32;
        let power = (Decimal::ONE + i).power(n);
        // Multiplied by the number of periods in a year at the end only: the rate is exact, a twelfth of it is not.
        let above = (balance * power - balloon) * rate;
        Ok(above / ((power - Decimal::ONE) * Decimal::from(year)))
    }

    fn exact(
        &mut self,
        row: usize,
        end: usize,
        rate: Decimal,
        grown: Decimal,
    ) -> Result<Decimal, Error> {
        self.walked(end - row)?;
        // From the last instalment back: what 1 paid then is worth at the end.
        let (mut worth, mut all) = (Decimal::ONE, Decimal::ZERO);
        for at in (row..end).rev() {
            let pause = self.paused(at);
            if pause.is_none() {
                all = all + worth;
            }
            if at > row && (pause.is_none() || pause == Some(Paused::Added)) {
                worth = worth * self.growth(at, rate);
            }
        }
        let first = match self.paused(row) {
            None | Some(Paused::Added) => grown,
            Some(_) => Decimal::whole(self.balance),
        };
        Ok((first * worth - Decimal::whole(self.balloon)) / all)
    }

    /// Another due date after the last.
    fn extend(&mut self) -> Result<(), Error> {
        let Due::Every { first, step, .. } = &self.loan.due else {
            return Err(Error::NotRepaid(self.due.len()));
        };
        too_many("rows", self.due.len() + 1, MAX)?;
        self.due.push(step.at(*first, self.due.len() as i64)?);
        let span = self.whole(self.due.len() - 1)?;
        self.spans.push(span);
        Ok(())
    }

    /// Goes through a period to its due date; false when all is repaid.
    fn period(&mut self, row: usize) -> Result<bool, Error> {
        if row == self.due.len() {
            self.extend()?;
        }
        let (from, to) = self.bounds(row);
        let rate = self.rate(from);
        self.begin(row, rate)?;

        let split = self
            .loan
            .change
            .is_some_and(|change| change.when == When::Day);
        let free = self.paused(row) == Some(Paused::Free);
        let mut open = Open {
            pieces: Vec::with_capacity(1),
            exact: Decimal::ZERO,
        };
        let mut at = from;
        loop {
            while let Some(early) = self.loan.events.get(self.early).filter(|e| e.date == at) {
                let rate = if split { self.rate(at) } else { rate };
                self.repay(row, *early, &mut open, rate)?;
                if self.balance == 0 && self.waiting == 0 && open.exact.is_zero() {
                    return Ok(false);
                }
            }
            let mut end = to;
            if let Some(early) = self.loan.events.get(self.early) {
                end = end.min(early.date);
            }
            if split {
                let next = self.loan.rates.partition_point(|rate| rate.from <= at);
                if let Some(next) = self.loan.rates.get(next) {
                    end = end.min(next.from);
                }
            }
            if !free && self.balance > 0 {
                let rate = if split { self.rate(at) } else { rate };
                let span = self.share(row, at, end)?;
                let base = self.flat().unwrap_or(self.balance);
                let piece = Piece::new(at, end, base, rate, span);
                open.exact = open.exact + piece.interest;
                open.pieces.push(piece);
            }
            at = end;
            if at == to {
                break;
            }
        }
        self.instalment(row, to, open)
    }

    /// Before a period: finds the instalment if there is none yet or the rate is another.
    fn begin(&mut self, row: usize, rate: Decimal) -> Result<(), Error> {
        // The usual formula and equal principal do not see a pause that is still to come: what it added is spread over the instalments after it.
        let usual = matches!(
            self.loan.kind,
            Kind::Equal(Instalment::Standard { .. }) | Kind::EqualPrincipal
        );
        let spread = self.grown && usual && self.end.is_some() && self.paused(row).is_none();
        let then = match self.level {
            None => Adjust::Instalment,
            Some(_) if spread => Adjust::Instalment,
            Some((_, with)) if with == rate => return Ok(()),
            Some((amount, _)) => {
                self.level = Some((amount, rate));
                self.loan.change.map_or(Adjust::Last, |change| change.then)
            }
        };
        let grown = Decimal::whole(self.balance) * self.growth(row, rate);
        self.adjust(row, then, rate, grown)
    }

    fn adjust(
        &mut self,
        row: usize,
        then: Adjust,
        rate: Decimal,
        grown: Decimal,
    ) -> Result<(), Error> {
        match then {
            Adjust::Instalment => self.find(row, rate, grown)?,
            Adjust::Term if matches!(self.loan.kind, Kind::Equal(_) | Kind::EqualPrincipal) => {
                self.end = None;
            }
            Adjust::Term | Adjust::Last => {}
        }
        Ok(())
    }

    fn repay(
        &mut self,
        row: usize,
        early: Event,
        open: &mut Open,
        rate: Decimal,
    ) -> Result<(), Error> {
        let bad = Error::BadEntry("events", self.early);
        let so_far = open.exact.money(self.loan.round_interest)?;
        let owed = sum([so_far, self.waiting])?;
        let (payment, principal) = match early.amount {
            Extra::Principal(amount) => (amount, amount),
            Extra::Payment(amount) => (amount, amount - owed),
            Extra::All => (sum([self.balance, owed])?, self.balance),
            Extra::Lent(amount) => (-amount, -amount),
        };
        let lent = matches!(early.amount, Extra::Lent(_));
        if principal < 0 && !lent || principal > self.balance {
            return Err(bad);
        }
        let now = !matches!(early.amount, Extra::Principal(_) | Extra::Lent(_));
        let opening = self.balance;
        self.balance = net([opening], [principal])?;
        self.balloon = self.balloon.min(self.balance);
        let (exact, pieces) = if now {
            self.waiting = 0;
            (
                std::mem::replace(&mut open.exact, Decimal::ZERO),
                std::mem::take(&mut open.pieces),
            )
        } else {
            (Decimal::ZERO, Vec::new())
        };
        self.rows.push(LoanRow {
            number: row + 1,
            kind: if lent { RowKind::Lent } else { RowKind::Early },
            date: early.date,
            opening,
            pieces,
            exact,
            interest: if now { so_far } else { 0 },
            payment,
            principal,
            added: 0,
            waiting: self.waiting,
            accrued: if now { 0 } else { so_far },
            closing: self.balance,
        });
        self.early += 1;
        if self.balance > 0 {
            // What the balance will have grown to at the end of this period, with what is open already.
            let rest = self.share(row, early.date, self.bounds(row).1)?;
            let balance = Decimal::whole(self.balance);
            let grown = balance + open.exact + (balance * rate).times(rest.over, rest.under);
            self.adjust(row, early.then, rate, grown)?;
        }
        Ok(())
    }

    /// The payment at the end of a period; false when all is repaid.
    fn instalment(&mut self, row: usize, date: Date, open: Open) -> Result<bool, Error> {
        let number = row + 1;
        let mut interest = open.exact.money(self.loan.round_interest)?;
        if let Some(lent) = self.flat().filter(|_| number == self.due.len()) {
            // All of it was agreed: what is left over by rounding is in the last one.
            let rate = self.rate(date);
            let all = self.all_flat(lent, rate)?.money(self.loan.round_interest)?;
            interest = net([all], [sum(self.rows.iter().map(|row| row.interest))?])?;
        }
        let pause = self.paused(row).filter(|_| self.balance > 0);
        let level = self.level.map_or(0, |level| level.0);
        let mut last = self.end == Some(number) || self.balance == 0;
        let owed = sum([interest, self.waiting])?;
        let mut added = 0;
        // The principal to be repaid; none if nothing at all is paid.
        let mut principal = match (&self.loan.kind, pause) {
            (_, Some(Paused::Paid | Paused::Free)) => Some(0),
            (_, Some(Paused::Added)) => {
                added = interest;
                None
            }
            (_, Some(Paused::Later)) => None,
            _ if last => None,
            (Kind::Equal(_), None) => Some(level.checked_sub(interest).ok_or(Error::TooLarge)?),
            (Kind::EqualPrincipal, None) => Some(level),
            (Kind::InterestOnly, None) => Some(0),
            (Kind::AtEnd { compound }, None) => {
                added = if *compound { interest } else { 0 };
                None
            }
            (Kind::Own(own), None) => match own.get(row) {
                Some(Own::Payment(amount)) => Some(amount - owed),
                Some(Own::Principal(amount)) => Some(*amount),
                _ => None,
            },
        };
        if let Some(amount) = principal.filter(|_| pause.is_none()) {
            let above = self.balance - self.balloon;
            if amount < 0 || amount == 0 && self.end.is_none() {
                return Err(Error::NotRepaid(number));
            }
            if matches!(self.loan.kind, Kind::Own(_)) && amount > above {
                return Err(Error::BadEntry("kind", row));
            }
            last |= self.end.is_none() && amount >= above;
            principal = Some(amount.min(above));
        }
        let opening = self.balance;
        let waits = matches!(pause, Some(Paused::Paid | Paused::Free));
        let (principal, payment) = match principal {
            _ if last => (opening, sum([opening, owed])?),
            Some(_) if waits => (0, interest),
            Some(principal) => (principal, sum([principal, owed])?),
            None => (0, 0),
        };
        if last || payment > 0 && !waits {
            self.waiting = 0;
        } else if payment == 0 && added == 0 {
            self.waiting = owed;
        }
        self.balance = net([opening, added], [principal])?;
        self.rows.push(LoanRow {
            number,
            kind: if pause.is_some() {
                RowKind::Paused
            } else {
                RowKind::Instalment
            },
            date,
            opening,
            pieces: open.pieces,
            exact: open.exact,
            interest,
            payment,
            principal,
            added,
            waiting: self.waiting,
            accrued: 0,
            closing: self.balance,
        });
        self.grown |= pause == Some(Paused::Added) && added > 0;
        Ok(!last && (self.balance > 0 || self.waiting > 0))
    }
}
