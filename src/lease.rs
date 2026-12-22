//! Amortised cost with effective interest, and leases.

use jiff::civil::Date;

use crate::dates::{Step, alike, bounds, fits};
use crate::days::{DayCount, Span, count};
use crate::decimal::Decimal;
use crate::error::Error;
use crate::flows::{Flow, Rates, Time, irr, xirr};
use crate::{Carry, MAX, MAX_STEPS, Way, net, sum, too_many};

/// What a yearly rate brings in one period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compound {
    /// The rate divided by so many periods in a year: 12 for months. The dates have to go with it: a table by the year has 1.
    Nominal(u32),
    /// The root: after so many periods it has grown by the rate. The dates have to go with it.
    Effective(u32),
    /// By days: (1 + rate) to the power of the part of a year.
    Days(DayCount),
}

impl Compound {
    fn check(&self) -> Result<(), Error> {
        match self {
            Self::Nominal(0) | Self::Effective(0) => Err(Error::BadInput("compound")),
            _ => Ok(()),
        }
    }

    /// How many periods it has in a year; none if it goes by days.
    fn periods(&self) -> Option<u32> {
        match self {
            Self::Nominal(year) | Self::Effective(year) => Some(*year),
            Self::Days(_) => None,
        }
    }

    /// 1 and its interest between two dates.
    fn growth(&self, rate: Decimal, from: Date, to: Date) -> Result<(Decimal, Span), Error> {
        let one = Decimal::ONE;
        let part = |year: u32| Span {
            days: crate::dates::between(from, to),
            over: 1,
            under: i64::from(year),
        };
        let (span, growth) = match self {
            Self::Nominal(year) => (part(*year), one + rate / Decimal::from(*year)),
            Self::Effective(1) => (part(1), one + rate),
            Self::Effective(year) => (part(*year), (one + rate).raise(one / Decimal::from(*year))),
            Self::Days(how) => {
                let span = count(from, to, how)?;
                let time = Decimal::whole(span.over) / Decimal::whole(span.under);
                let base = one + rate;
                let growth = if time == one { base } else { base.raise(time) };
                (span, growth)
            }
        };
        if !growth.is_more() || !growth.good() {
            return Err(Error::BadInput("rate"));
        }
        Ok((growth, span))
    }
}

/// Something carried at amortised cost: a bond, a loan with fees.
#[derive(Clone, Debug, PartialEq)]
pub struct Amortise {
    /// When it begins.
    pub start: Date,
    /// What it is carried at in the beginning: the price with its costs, or what was received less costs. Above nought for an asset and for a debt.
    pub amount: i64,
    /// What comes back, or is paid, in order, each after the start; it lowers what is carried.
    pub flows: Vec<Flow>,
    /// The effective rate a year; `None` if it is to be found.
    pub rate: Option<Decimal>,
    /// What the rate brings from one flow to the next. With [`Compound::Nominal`] and [`Compound::Effective`] every flow counts as one period after the one before, and has to be about one: moved by 10 days at most, and by less than half of it.
    pub compound: Compound,
    /// How it is rounded.
    pub carry: Carry,
}

/// A row of [`Amortised`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmortisedRow {
    /// The day of the flow.
    pub date: Date,
    /// Carried before.
    pub opening: i64,
    /// The part of a year since the flow before.
    pub span: Span,
    /// The interest, not rounded.
    pub exact: Decimal,
    /// The interest as it is booked.
    pub interest: i64,
    /// What came back or was paid.
    pub flow: i64,
    /// Carried after: `opening` + `interest` − `flow`.
    pub closing: i64,
}

/// What [`amortise`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Amortised {
    /// The effective rate a year, with 20 digits if it was found.
    pub rate: Decimal,
    /// Each flow.
    pub rows: Vec<AmortisedRow>,
    /// What is still carried after the last flow: 0 if the rate was found. If it is not 0 with a rate that was given, that rate and these flows do not belong together, or there is more to come.
    pub left: i64,
}

/// The table of amortised cost with the effective interest method.
///
/// If the rate is found here the last row ends at 0. With a rate that is given, look at [`Amortised::left`].
pub fn amortise(what: &Amortise) -> Result<Amortised, Error> {
    let rounding = what.carry.rounding().check("carry")?;
    what.compound.check()?;
    too_many("flows", what.flows.len(), MAX)?;
    if what.amount <= 0 {
        return Err(Error::BadInput("amount"));
    }
    if what.flows.is_empty() {
        return Err(Error::BadInput("flows"));
    }
    let mut last = what.start;
    for (at, flow) in what.flows.iter().enumerate() {
        let fits = |year| alike(last, flow.date, year);
        if flow.date <= last || !what.compound.periods().is_none_or(fits) {
            return Err(Error::BadEntry("flows", at));
        }
        last = flow.date;
    }
    let rate = match what.rate {
        Some(rate) => rate,
        None => found(what)?.only()?,
    };
    let exact = matches!(what.carry, Carry::Exact(_));
    let mut rows = Vec::with_capacity(what.flows.len());
    let (mut date, mut opening) = (what.start, what.amount);
    let mut carried = Decimal::whole(opening);
    for (at, flow) in what.flows.iter().enumerate() {
        let (growth, span) = what.compound.growth(rate, date, flow.date)?;
        let interest = carried * (growth - Decimal::ONE);
        carried = carried + interest - Decimal::whole(flow.amount);
        let closing = if what.rate.is_none() && at + 1 == what.flows.len() {
            0
        } else if exact {
            carried.money(rounding)?
        } else {
            net([opening, interest.money(rounding)?], [flow.amount])?
        };
        if !exact {
            carried = Decimal::whole(closing);
        }
        rows.push(AmortisedRow {
            date: flow.date,
            opening,
            span,
            exact: interest.sound()?,
            interest: net([closing, flow.amount], [opening])?,
            flow: flow.amount,
            closing,
        });
        (date, opening) = (flow.date, closing);
    }
    Ok(Amortised {
        rate,
        rows,
        left: opening,
    })
}

fn found(what: &Amortise) -> Result<Rates, Error> {
    let digits = Way::HalfEven.digits(20);
    let year = match &what.compound {
        Compound::Days(how) => {
            let mut flows = vec![Flow {
                date: what.start,
                amount: -what.amount,
            }];
            flows.extend(&what.flows);
            return xirr(&flows, &Time::Days(how.clone()), digits);
        }
        Compound::Nominal(year) | Compound::Effective(year) => *year,
    };
    let mut amounts = vec![-what.amount];
    amounts.extend(what.flows.iter().map(|flow| flow.amount));
    let mut out = irr(&amounts, digits)?;
    let yearly = |rate: Decimal| {
        let grown = if what.compound == Compound::Nominal(year) {
            rate * Decimal::from(year)
        } else {
            (Decimal::ONE + rate).power(year) - Decimal::ONE
        };
        grown.round(digits)
    };
    for rate in &mut out.rates {
        *rate = yearly(*rate)?;
    }
    Ok(out)
}

/// How the cost of a lease is spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cost {
    /// The right of use goes down by the same amount each period, for so many of them, and the interest comes on top: IFRS 16, CAS 21, finance leases of ASC 842.
    Straight(u32),
    /// Interest and what the right of use goes down by are together the same each period: operating leases of ASC 842.
    Even,
}

/// A lease as the lessee counts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Lease {
    /// The day it begins.
    pub start: Date,
    /// The periods of the table, one after the other from the start; mostly months.
    pub step: Step,
    /// One for each period, 0 where nothing is paid. What is guaranteed or paid for buying it at the end is in the last one.
    pub payments: Vec<i64>,
    /// Payments come at the beginning of their period; the first one then never is part of the liability. Else at its end.
    pub advance: bool,
    /// The yearly rate.
    pub rate: Decimal,
    /// What the rate brings in a period.
    pub compound: Compound,
    /// Paid before the start, without the first of `payments`.
    pub prepaid: i64,
    /// Costs of getting the lease.
    pub costs: i64,
    /// What it will cost to restore the thing in the end, at its present value.
    pub restoring: i64,
    /// What the lessor gave.
    pub incentives: i64,
    /// How its cost is spread.
    pub cost: Cost,
    /// In order, one at the beginning of a period at most.
    pub changes: Vec<LeaseChange>,
    /// How it is rounded.
    pub carry: Carry,
}

/// Something new about a lease.
#[derive(Clone, Debug, PartialEq)]
pub struct LeaseChange {
    /// At the beginning of which period, counted from 1; the first there may be is 2. One more than there are periods is the end of the last one.
    pub period: usize,
    /// What is new; `None` ends the lease.
    pub new: Option<New>,
    /// What is paid for ending or changing it, at once and as an expense; below nought if it is received.
    pub paid: i64,
}

/// A lease from a change on.
#[derive(Clone, Debug, PartialEq)]
pub struct New {
    /// What was given back, if anything: less space, less time.
    pub cut: Option<Cut>,
    /// All payments from here on, one for each period.
    pub payments: Vec<i64>,
    /// The rate from here on.
    pub rate: Decimal,
    /// How the cost is spread from here on.
    pub cost: Cost,
}

/// A part of a lease that ends. The difference between what goes out of the liability and out of the right of use is a gain or a loss at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The part of the right of use that is kept: 0.5 for a half.
    pub asset: Decimal,
    /// The part of the liability that is kept.
    pub liability: Kept,
}

/// How much of the liability is kept.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept {
    /// This part of it.
    Share(Decimal),
    /// What these payments, one for each period from here on, are worth at the rate so far.
    Payments(Vec<i64>),
}

/// A period of a [`LeasePlan`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeaseRow {
    /// Its first day.
    pub from: Date,
    /// The first day of the next one.
    pub to: Date,
    /// The liability before, with what a change at the beginning did.
    pub opening: i64,
    /// What is paid in it and lowers the liability. The payment at the start of the lease is not here but in [`LeasePlan::first`].
    pub payment: i64,
    /// The interest, not rounded.
    pub exact: Decimal,
    /// The interest.
    pub interest: i64,
    /// The liability after.
    pub closing: i64,
    /// What the right of use goes down by.
    pub depreciation: i64,
    /// The right of use after.
    pub asset: i64,
}

/// What a [`LeaseChange`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Altered {
    /// At the beginning of which period.
    pub period: usize,
    /// The liability before.
    pub liability: i64,
    /// The right of use before.
    pub asset: i64,
    /// What went out of the liability with what was given back.
    pub liability_cut: i64,
    /// What went out of the right of use with it.
    pub asset_cut: i64,
    /// By how much the liability became more, or less, by the new payments and the new rate.
    pub adjusted: i64,
    /// How much of that went to the right of use: all, unless it would be below nought.
    pub to_asset: i64,
    /// Gain at once, with what was paid taken off; below nought for a loss.
    pub gain: i64,
}

/// What [`lease`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct LeasePlan {
    /// Paid on the day it begins, as part of the right of use.
    pub first: i64,
    /// The liability in the beginning, without `first`.
    pub liability: i64,
    /// The same, not rounded.
    pub exact: Decimal,
    /// The right of use in the beginning.
    pub asset: i64,
    /// Each period.
    pub rows: Vec<LeaseRow>,
    /// What each change did.
    pub altered: Vec<Altered>,
}

/// The state of a lease between two periods.
struct Book {
    liability: Decimal,
    asset: Decimal,
    shown: (i64, i64),
    payments: Vec<i64>,
    /// The first of `payments` is for this period, from 0 on.
    since: usize,
    rate: Decimal,
    /// 1 and its interest for a period, as long as all are alike.
    growth: Option<Decimal>,
    /// What the right of use goes down by with [`Cost::Straight`], else the cost of a period; and until which period.
    level: Decimal,
    until: usize,
    even: bool,
}

/// The table of a lease: liability, interest, right of use.
pub fn lease(what: &Lease) -> Result<LeasePlan, Error> {
    let rounding = what.carry.rounding().check("carry")?;
    let exact = matches!(what.carry, Carry::Exact(_));
    let days = check(what)?;
    let first = if what.advance {
        what.payments.first().copied().unwrap_or_default()
    } else {
        0
    };
    let mut payments = what.payments.clone();
    if let Some(one) = payments.first_mut().filter(|_| what.advance) {
        *one = 0;
    }
    let worth = present(what, &payments, what.rate, &days, 0)?;
    let liability = worth.money(rounding)?;
    let extra = sum([first, what.prepaid, what.costs, what.restoring])?;
    let extra = net([extra], [what.incentives])?;
    let asset = sum([liability, extra])?;
    if asset < 0 {
        return Err(Error::BadInput("incentives"));
    }
    let whole = Decimal::whole;
    let mut book = Book {
        liability: if exact { worth } else { whole(liability) },
        asset: if exact {
            worth + whole(extra)
        } else {
            whole(asset)
        },
        shown: (liability, asset),
        payments,
        since: 0,
        rate: what.rate,
        growth: None,
        level: Decimal::ZERO,
        until: 0,
        even: false,
    };
    book.spread(what.cost)?;
    let mut out = LeasePlan {
        first,
        liability,
        exact: worth.sound()?,
        asset,
        rows: Vec::with_capacity(days.len()),
        altered: Vec::new(),
    };
    let mut changes = what.changes.iter().enumerate().peekable();
    let mut at = 0;
    loop {
        if let Some((place, change)) = changes.next_if(|(_, change)| change.period == at + 1) {
            let altered = book.change(what, change, place, at, &days)?;
            out.altered.push(altered);
            if change.new.is_none() {
                break;
            }
        }
        if at >= book.since + book.payments.len() && at >= book.until {
            break;
        }
        let (Some(from), Some(to)) = (days.get(at), days.get(at + 1)) else {
            break;
        };
        out.rows.push(book.period(what, at, *from, *to)?);
        at += 1;
    }
    match changes.next() {
        // After the end.
        Some((place, _)) => Err(Error::BadEntry("changes", place)),
        None => Ok(out),
    }
}

/// What payments are worth at the beginning of the period `at`, where the first of them belongs to.
fn present(
    what: &Lease,
    payments: &[i64],
    rate: Decimal,
    days: &[Date],
    at: usize,
) -> Result<Decimal, Error> {
    // From the last one back.
    let mut worth = Decimal::ZERO;
    let days: Vec<&Date> = days.iter().skip(at).take(payments.len() + 1).collect();
    let mut known: Option<(Span, Decimal)> = None;
    for (payment, day) in payments.iter().zip(days.windows(2)).rev() {
        let [from, to] = day else {
            return Err(Error::TooLarge);
        };
        // Periods are mostly alike: a root is only taken where they are not.
        let same = !matches!(what.compound, Compound::Days(_));
        let growth = match known.filter(|_| same) {
            Some((_, growth)) => growth,
            None => {
                let (growth, span) = what.compound.growth(rate, **from, **to)?;
                known = Some((span, growth));
                growth
            }
        };
        let payment = Decimal::whole(*payment);
        worth = if what.advance {
            worth / growth + payment
        } else {
            (worth + payment) / growth
        };
    }
    Ok(worth)
}

impl Book {
    /// How the cost goes on from here.
    fn spread(&mut self, cost: Cost) -> Result<(), Error> {
        let periods = self.payments.len();
        let end = match cost {
            Cost::Straight(periods) => {
                self.level = self.asset / Decimal::from(periods);
                self.even = false;
                periods as usize
            }
            Cost::Even => {
                // All that is still to be paid, and what was paid for more than the liability.
                let paid = Decimal::whole(sum(self.payments.iter().copied())?);
                let all = self.asset + paid - self.liability;
                self.level = all / Decimal::whole(periods as i64);
                self.even = true;
                periods
            }
        };
        self.until = self.since + end;
        Ok(())
    }

    fn period(&mut self, what: &Lease, at: usize, from: Date, to: Date) -> Result<LeaseRow, Error> {
        let rounding = what.carry.rounding();
        let exact = matches!(what.carry, Carry::Exact(_));
        let place = at - self.since;
        let payment = self.payments.get(place).copied().unwrap_or_default();
        let last = place + 1 >= self.payments.len();
        let growth = match self.growth {
            Some(growth) => growth,
            None => what.compound.growth(self.rate, from, to)?.0,
        };
        if !matches!(what.compound, Compound::Days(_)) {
            self.growth = Some(growth);
        }
        let paid = Decimal::whole(payment);
        let bears = if what.advance {
            self.liability - paid
        } else {
            self.liability
        };
        let interest = bears * (growth - Decimal::ONE);
        self.liability = self.liability + interest - paid;
        let (opening, asset) = self.shown;
        let closing = if last {
            0
        } else if exact {
            self.liability.money(rounding)?
        } else {
            net([opening, interest.money(rounding)?], [payment])?
        };
        let booked = net([closing, payment], [opening])?;

        let down = if self.even {
            // With what is booked where that goes on, so that both together are what the period costs.
            self.level
                - if exact {
                    interest
                } else {
                    Decimal::whole(booked)
                }
        } else {
            self.level
        };
        self.asset = self.asset - down;
        let left = if at + 1 >= self.until {
            0
        } else if exact {
            self.asset.money(rounding)?
        } else {
            net([asset], [down.money(rounding)?])?
        };
        if !exact || last {
            self.liability = Decimal::whole(closing);
        }
        if !exact || left == 0 {
            self.asset = Decimal::whole(left);
        }
        self.shown = (closing, left);
        Ok(LeaseRow {
            from,
            to,
            opening,
            payment,
            exact: interest.sound()?,
            interest: booked,
            closing,
            depreciation: net([asset], [left])?,
            asset: left,
        })
    }

    fn change(
        &mut self,
        what: &Lease,
        change: &LeaseChange,
        place: usize,
        at: usize,
        days: &[Date],
    ) -> Result<Altered, Error> {
        let rounding = what.carry.rounding();
        let exact = matches!(what.carry, Carry::Exact(_));
        let (liability, asset) = self.shown;
        let mut altered = Altered {
            period: at + 1,
            liability,
            asset,
            liability_cut: liability,
            asset_cut: asset,
            adjusted: 0,
            to_asset: 0,
            gain: 0,
        };
        let Some(new) = &change.new else {
            altered.gain = net([liability], [asset, change.paid])?;
            return Ok(altered);
        };
        let one = Decimal::ONE;
        let part = |share: Decimal| !share.is_less() && share <= one;
        let (mut kept, mut use_kept) = (self.liability, self.asset);
        if let Some(cut) = &new.cut {
            kept = match &cut.liability {
                Kept::Share(share) if part(*share) => kept * *share,
                Kept::Payments(payments) => present(what, payments, self.rate, days, at)?,
                Kept::Share(_) => return Err(Error::BadEntry("changes", place)),
            };
            // A millionth of the smallest unit is only what rounding left, also of a liability that is paid.
            let more = (kept - self.liability) * Decimal::whole(1_000_000);
            if !part(cut.asset) || more > one {
                return Err(Error::BadEntry("changes", place));
            }
            use_kept = use_kept * cut.asset;
        }
        let (kept_shown, use_shown) = (kept.money(rounding)?, use_kept.money(rounding)?);
        if new.cut.is_none() {
            altered.liability_cut = 0;
            altered.asset_cut = 0;
        } else {
            altered.liability_cut = net([liability], [kept_shown])?;
            altered.asset_cut = net([asset], [use_shown])?;
        }
        let base = (
            net([liability], [altered.liability_cut])?,
            net([asset], [altered.asset_cut])?,
        );
        let worth = present(what, &new.payments, new.rate, days, at)?;
        let now = worth.money(rounding)?;
        altered.adjusted = net([now], [base.0])?;
        altered.to_asset = altered.adjusted.max(-base.1);
        let over = net([altered.to_asset], [altered.adjusted])?;
        let gain = net([altered.liability_cut], [altered.asset_cut])?;
        altered.gain = net([gain, over], [change.paid])?;
        self.shown = (now, sum([base.1, altered.to_asset])?);
        self.asset = if exact {
            let asset = use_kept + worth - kept;
            if asset.is_less() {
                Decimal::ZERO
            } else {
                asset
            }
        } else {
            Decimal::whole(self.shown.1)
        };
        self.liability = if exact { worth } else { Decimal::whole(now) };
        self.payments.clone_from(&new.payments);
        self.since = at;
        self.rate = new.rate;
        self.growth = None;
        self.spread(new.cost)?;
        Ok(altered)
    }
}

/// Every day a period begins or ends, for the longest the lease ever gets.
fn check(what: &Lease) -> Result<Vec<Date>, Error> {
    what.compound.check()?;
    what.step.check()?;
    let goes = |year| fits(what.step, year);
    if !what.compound.periods().is_none_or(goes) {
        return Err(Error::BadInput("compound"));
    }
    let length = |payments: &[i64], cost: Cost| -> Option<usize> {
        let fine = !payments.is_empty() && payments.iter().all(|payment| *payment >= 0);
        match cost {
            Cost::Straight(0) => None,
            Cost::Straight(periods) => fine.then(|| payments.len().max(periods as usize)),
            Cost::Even => fine.then_some(payments.len()),
        }
    };
    let mut longest = length(&what.payments, what.cost).ok_or(Error::BadInput("payments"))?;
    for (field, amount) in [
        ("prepaid", what.prepaid),
        ("costs", what.costs),
        ("restoring", what.restoring),
        ("incentives", what.incentives),
    ] {
        if amount < 0 {
            return Err(Error::BadInput(field));
        }
    }
    let (mut last, mut steps) = (1, longest);
    for (at, change) in what.changes.iter().enumerate() {
        let bad = Error::BadEntry("changes", at);
        if change.period <= last {
            return Err(bad);
        }
        last = change.period;
        if let Some(new) = &change.new {
            let more = length(&new.payments, new.cost).ok_or(bad)?;
            too_many("periods", more, MAX)?;
            let kept = match &new.cut {
                Some(Cut {
                    liability: Kept::Payments(payments),
                    ..
                }) => payments.len(),
                _ => 0,
            };
            longest = longest.max(last.saturating_add(more.max(kept)));
            steps = steps.saturating_add(more.max(kept));
        }
    }
    too_many("periods", longest, MAX)?;
    too_many("steps", steps, MAX_STEPS)?;
    bounds(what.start, what.step, longest + 1)
}
