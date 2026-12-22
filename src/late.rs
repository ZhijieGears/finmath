//! Interest and penalties for what is paid late, and what a payment is used for.

use jiff::civil::Date;

use crate::dates::later;
use crate::days::{DayCount, count};
use crate::decimal::{Decimal, Rounding};
use crate::error::Error;
use crate::interest::{Piece, Rate, holds, in_order};
use crate::{MAX, MAX_STEPS, sum, too_many};

/// What a claim or a part of a payment is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Costs, and [`LateTerms::fee`].
    Costs,
    /// Interest for paying late: made here, never a claim.
    Late,
    /// Interest of the contract.
    Interest,
    /// Principal, or the price of goods.
    Principal,
}

/// Something that is owed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    /// The last day on which it is paid in time.
    pub due: Date,
    /// What it is for.
    pub part: Part,
    /// How much, above nought.
    pub amount: i64,
    /// Whether it bears interest when it is late.
    pub bears: bool,
}

/// A payment that came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Paid {
    /// When.
    pub date: Date,
    /// How much, above nought.
    pub amount: i64,
}

/// Days after the due date on which nothing happens yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grace {
    /// So many; later than that, interest counts from the due date.
    FromDue(u32),
    /// So many, and they stay free: interest counts from their end.
    FromEnd(u32),
}

/// The rates for paying late.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LateRates {
    /// By the calendar, in order: rates that are fixed anew from time to time. The first from the first due date or before.
    ByDate(Vec<Rate>),
    /// By how long it is late: from so many days after the due date on, in order. The first has to be 0.
    ByDays(Vec<(u32, Decimal)>),
}

/// The most that interest for paying one claim late may come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// This part of the claim: 0.05 is 5 %.
    Share(Decimal),
    /// So much.
    Amount(i64),
}

/// A fee for paying a claim late; a share is one of the whole claim: 0.05 is 5 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fee {
    /// So much.
    Amount(i64),
    /// This part of the claim.
    Share(Decimal),
    /// Whichever is more.
    More(i64, Decimal),
    /// Whichever is less.
    Less(i64, Decimal),
}

/// What a payment is used for first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    /// Everything of the claim that has been due longest, in the order of `parts`; then the next one.
    Oldest,
    /// The first of `parts` for all claims, the one due longest first; then the next part.
    Parts,
}

/// What was agreed, or the law says, about paying late.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LateTerms {
    /// The rates.
    pub rates: LateRates,
    /// How days are counted: [`DayCount::PerDay`] if the rate is one for a day.
    pub days: DayCount,
    /// The days that are free.
    pub grace: Grace,
    /// Days on which interest that is still open is added to what bears interest, in order; empty for never.
    pub compound: Vec<Date>,
    /// The most there may be for each claim, without the fee.
    pub limit: Option<Limit>,
    /// Once for each claim that is late after the days of grace.
    pub fee: Option<Fee>,
    /// What payments are used for first: each [`Part`] once.
    pub parts: [Part; 4],
    /// Whether claims or parts go first.
    pub order: Order,
    /// For the interest of each claim, all of it up to a day together, and for a share.
    pub rounding: Rounding,
}

/// What a payment was used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Use {
    /// Which payment, from 0 on.
    pub payment: usize,
    /// Which claim, from 0 on.
    pub claim: usize,
    /// For what.
    pub part: Part,
    /// How much of it.
    pub amount: i64,
}

/// How a claim stands in the end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// What is left of the claim itself.
    pub amount: i64,
    /// What is left of the fee.
    pub fee: i64,
    /// What is left of the interest for paying late.
    pub late: i64,
    /// All of that interest, paid or not.
    pub charged: i64,
    /// The interest before rounding and before the limit.
    pub exact: Decimal,
    /// Of what it is made. `from` of a piece is the day before the first one that counts, `to` the last.
    pub pieces: Vec<Piece>,
}

/// What [`late`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Late {
    /// Every claim, in the order given.
    pub claims: Vec<Open>,
    /// What the payments were used for, in that order.
    pub uses: Vec<Use>,
    /// What was left of each payment because nothing more was due.
    pub left: Vec<i64>,
}

struct Running {
    claim: Claim,
    /// Interest is counted up to and with this day; more comes once it is later than `free`.
    from: Date,
    free: Date,
    paid: i64,
    fee: i64,
    fee_paid: i64,
    late_paid: i64,
    charged: i64,
    /// Interest that bears interest.
    compound: i64,
    exact: Decimal,
    pieces: Vec<Piece>,
}

/// Interest and fees for what is paid late, up to and with a day, and what each payment is used for.
///
/// The day something is due does not count, the day it is paid does. A payment is used for what is due on its day; what is left over is not kept for later. Payments after `until` are an error, claims due later stay as they are.
pub fn late(
    claims: &[Claim],
    paid: &[Paid],
    until: Date,
    terms: &LateTerms,
) -> Result<Late, Error> {
    too_many("claims", claims.len(), MAX)?;
    too_many("paid", paid.len(), MAX)?;
    check(claims, paid, until, terms)?;
    let grace = match terms.grace {
        Grace::FromDue(days) | Grace::FromEnd(days) => i64::from(days),
    };
    let mut all = Vec::with_capacity(claims.len());
    for claim in claims {
        let free = later(claim.due, grace)?;
        all.push(Running {
            claim: *claim,
            from: match terms.grace {
                Grace::FromDue(_) => claim.due,
                Grace::FromEnd(_) => free,
            },
            free,
            paid: 0,
            fee: 0,
            fee_paid: 0,
            late_paid: 0,
            charged: 0,
            compound: 0,
            exact: Decimal::ZERO,
            pieces: Vec::new(),
        });
    }
    let mut oldest: Vec<usize> = (0..all.len()).collect();
    oldest.sort_by_key(|at| claims.get(*at).map(|claim| claim.due));

    let mut out = Late {
        claims: Vec::new(),
        uses: Vec::new(),
        left: Vec::with_capacity(paid.len()),
    };
    let mut steps = 0;
    let mut pass = |all: &mut [Running], day: Date| {
        steps += all.len();
        too_many("steps", steps, MAX_STEPS)?;
        all.iter_mut().try_for_each(|one| one.pass(day, terms))
    };
    let mut compound = terms
        .compound
        .iter()
        .filter(|day| **day <= until)
        .peekable();
    let mut add = |all: &mut [Running], day: Date| -> Result<(), Error> {
        while let Some(day) = compound.next_if(|next| **next <= day) {
            pass(all, *day)?;
            for one in all.iter_mut() {
                one.compound = one.charged - one.late_paid;
            }
        }
        pass(all, day)
    };
    for (at, payment) in paid.iter().enumerate() {
        add(&mut all, payment.date)?;
        let mut left = payment.amount;
        let mut take = |claim: usize, part: Part| {
            let Some(one) = all
                .get_mut(claim)
                .filter(|one| one.claim.due <= payment.date)
            else {
                return;
            };
            let mut used = 0;
            if part == Part::Late {
                used = left.min(one.charged - one.late_paid);
                one.late_paid += used;
                one.compound = one.compound.min(one.charged - one.late_paid);
            } else {
                if part == Part::Costs {
                    used = left.min(one.fee - one.fee_paid);
                    one.fee_paid += used;
                }
                if part == one.claim.part {
                    let more = (left - used).min(one.claim.amount - one.paid);
                    one.paid += more;
                    used += more;
                }
            }
            left -= used;
            if used > 0 {
                out.uses.push(Use {
                    payment: at,
                    claim,
                    part,
                    amount: used,
                });
            }
        };
        match terms.order {
            Order::Oldest => {
                for claim in &oldest {
                    terms.parts.iter().for_each(|part| take(*claim, *part));
                }
            }
            Order::Parts => {
                for part in terms.parts {
                    oldest.iter().for_each(|claim| take(*claim, part));
                }
            }
        }
        out.left.push(left);
    }
    add(&mut all, until)?;
    out.claims = all
        .into_iter()
        .map(|one| Open {
            amount: one.claim.amount - one.paid,
            fee: one.fee - one.fee_paid,
            late: one.charged - one.late_paid,
            charged: one.charged,
            exact: one.exact,
            pieces: one.pieces,
        })
        .collect();
    Ok(out)
}

fn check(claims: &[Claim], paid: &[Paid], until: Date, terms: &LateTerms) -> Result<(), Error> {
    terms.rounding.check("rounding")?;
    for (at, claim) in claims.iter().enumerate() {
        if claim.amount <= 0 || claim.part == Part::Late {
            return Err(Error::BadEntry("claims", at));
        }
    }
    let mut last = None;
    for (at, one) in paid.iter().enumerate() {
        if one.amount <= 0 || one.date > until || last.is_some_and(|last| one.date < last) {
            return Err(Error::BadEntry("paid", at));
        }
        last = Some(one.date);
    }
    let fits = match terms.fee {
        None => true,
        Some(Fee::Amount(amount)) => amount >= 0,
        Some(Fee::Share(share)) => !share.is_less(),
        Some(Fee::More(amount, share) | Fee::Less(amount, share)) => {
            amount >= 0 && !share.is_less()
        }
    };
    if !fits {
        return Err(Error::BadInput("fee"));
    }
    match terms.limit {
        Some(Limit::Share(share)) if share.is_less() => return Err(Error::BadInput("limit")),
        Some(Limit::Amount(..0)) => return Err(Error::BadInput("limit")),
        _ => {}
    }
    for (at, part) in terms.parts.iter().enumerate() {
        if terms.parts.iter().skip(at + 1).any(|other| other == part) {
            return Err(Error::BadInput("parts"));
        }
    }
    too_many("compound", terms.compound.len(), MAX)?;
    if let Some(first) = terms.compound.first() {
        in_order("compound", *first, terms.compound.iter().copied())?;
    }
    let first = claims.iter().map(|claim| claim.due).min().unwrap_or(until);
    match &terms.rates {
        LateRates::ByDate(rates) => {
            too_many("rates", rates.len(), MAX)?;
            in_order("rates", first, rates.iter().map(|rate| rate.from))?;
            match rates.iter().position(|rate| rate.rate.is_less()) {
                Some(at) => Err(Error::BadEntry("rates", at)),
                None => Ok(()),
            }
        }
        LateRates::ByDays(rates) => {
            too_many("rates", rates.len(), MAX)?;
            let mut next = 0;
            for (at, (after, rate)) in rates.iter().enumerate() {
                if at == 0 && *after != 0 || at > 0 && *after < next || rate.is_less() {
                    return Err(Error::BadEntry("rates", at));
                }
                next = after.saturating_add(1);
            }
            if rates.is_empty() {
                return Err(Error::BadInput("rates"));
            }
            Ok(())
        }
    }
}

impl Running {
    /// Interest up to and with this day.
    fn pass(&mut self, day: Date, terms: &LateTerms) -> Result<(), Error> {
        let open = self.claim.amount - self.paid;
        if day <= self.free {
            return Ok(());
        }
        if open == 0 && self.compound == 0 {
            // Interest that is still open may be added later, and counts from then on.
            self.from = self.from.max(day);
            return Ok(());
        }
        if let Some(fee) = terms.fee.filter(|_| self.fee == 0) {
            let part = |share| (Decimal::whole(self.claim.amount) * share).money(terms.rounding);
            self.fee = match fee {
                Fee::Amount(amount) => amount,
                Fee::Share(share) => part(share)?,
                Fee::More(amount, share) => amount.max(part(share)?),
                Fee::Less(amount, share) => amount.min(part(share)?),
            };
        }
        let base = if self.claim.bears { open } else { 0 };
        let base = sum([base, self.compound])?;
        while self.from < day {
            let (rate, next) = self.rate(terms)?;
            let to = next.map_or(day, |next| next.min(day));
            if base > 0 {
                // The day it is due does not count and the last one does. Where it matters which days they are, they are counted as days that begin a day later.
                let span = match terms.days {
                    DayCount::Thirty360
                    | DayCount::Thirty360Us
                    | DayCount::Thirty360E
                    | DayCount::Thirty360EIsda { .. }
                    | DayCount::Thirty360EPlus
                    | DayCount::Thirty365
                    | DayCount::ActActIcma { .. } => count(self.from, to, &terms.days)?,
                    _ => count(later(self.from, 1)?, later(to, 1)?, &terms.days)?,
                };
                let piece = Piece::new(self.from, to, base, rate, span);
                self.exact = self.exact + piece.interest;
                self.pieces.push(piece);
            }
            self.from = to;
        }
        let most = match terms.limit {
            None => i64::MAX,
            Some(Limit::Amount(most)) => most,
            Some(Limit::Share(share)) => {
                (Decimal::whole(self.claim.amount) * share).money(terms.rounding)?
            }
        };
        self.charged = self.exact.money(terms.rounding)?.min(most);
        Ok(())
    }

    /// The rate for the day after `from`, and the last day it holds.
    fn rate(&self, terms: &LateTerms) -> Result<(Decimal, Option<Date>), Error> {
        match &terms.rates {
            LateRates::ByDate(rates) => {
                let at = holds(rates, later(self.from, 1)?).unwrap_or(0);
                let rate = rates.get(at).map_or(Decimal::ZERO, |rate| rate.rate);
                let next = rates.get(at + 1).map(|rate| later(rate.from, -1));
                Ok((rate, next.transpose()?))
            }
            LateRates::ByDays(rates) => {
                let gone = crate::dates::between(self.claim.due, self.from);
                let next = rates.partition_point(|(after, _)| i64::from(*after) <= gone);
                let rate = rates.get(next.saturating_sub(1));
                let begins = rates
                    .get(next)
                    .map(|(after, _)| later(self.claim.due, i64::from(*after)));
                Ok((
                    rate.map_or(Decimal::ZERO, |rate| rate.1),
                    begins.transpose()?,
                ))
            }
        }
    }
}
