#![doc = include_str!("../README.md")]

mod asset;
mod dates;
mod days;
mod decimal;
mod error;
mod flows;
mod interest;
mod late;
mod lease;
mod loan;
mod money;
mod stock;

pub use asset::{
    Asset, AssetPlan, AssetRow, AssetYear, By, Change, First, Last, Method, Pace, Sale, Sold, Then,
    What, depreciate, years,
};
pub use dates::{Step, dates};
pub use days::{Calendar, DayCount, Roll, Span, count};
pub use decimal::{Decimal, Digits, Rounding, Way};
pub use error::Error;
pub use flows::{Flow, Rates, Time, Unit, Worth, WorthStep, irr, mirr, npv, xirr, xnpv};
pub use interest::{Accrued, Balance, Each, Piece, Quote, Rate, accrue, convert};
pub use late::{
    Claim, Fee, Grace, Late, LateRates, LateTerms, Limit, Open, Order, Paid, Part, Use, late,
};
pub use lease::{
    Altered, Amortise, Amortised, AmortisedRow, Compound, Cost, Cut, Kept, Lease, LeaseChange,
    LeasePlan, LeaseRow, New, amortise, lease,
};
pub use loan::{
    Adjust, Broken, Due, Event, Extra, Instalment, Interest, Kind, Level, Loan, LoanRow, Own,
    Pause, Paused, Plan, RateChange, RowKind, Spread, When, plan,
};
pub use money::Annuity;
pub use stock::{Layer, Move, Stock, StockMethod, StockRow, Taken, stock};

/// Entries in any list that is given, and rows in any table that is made, at most.
pub const MAX: usize = 100_000;

/// Steps in one call at most, where rows are gone through more than once: about a second of work.
pub const MAX_STEPS: usize = 10_000_000;

/// How exactly amounts go on from one row to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Carry {
    /// Each row is rounded and the next one goes on from that, as it is booked. What is left over is in the last row.
    Rounded(Rounding),
    /// The unrounded amounts go on, and each balance shown is rounded; a row is the difference of two of them. Rows that are alike may differ by one.
    Exact(Rounding),
}

impl Carry {
    pub(crate) fn rounding(self) -> Rounding {
        match self {
            Self::Rounded(rounding) | Self::Exact(rounding) => rounding,
        }
    }
}

pub(crate) fn too_many(what: &'static str, count: usize, most: usize) -> Result<(), Error> {
    if count > most {
        return Err(Error::TooMany(what));
    }
    Ok(())
}

impl Rounding {
    pub(crate) fn check(self, field: &'static str) -> Result<Self, Error> {
        if self.to < 1 {
            return Err(Error::BadInput(field));
        }
        Ok(self)
    }
}

impl Digits {
    pub(crate) fn check(self, field: &'static str) -> Result<Self, Error> {
        if self.digits > 20 {
            return Err(Error::BadInput(field));
        }
        Ok(self)
    }
}

/// Amounts added up, or an error if they do not fit.
pub(crate) fn sum(amounts: impl IntoIterator<Item = i64>) -> Result<i64, Error> {
    amounts
        .into_iter()
        .try_fold(0_i64, i64::checked_add)
        .ok_or(Error::TooLarge)
}

/// Amounts added up and others taken off, or an error if what comes out does not fit.
pub(crate) fn net<const A: usize, const B: usize>(
    more: [i64; A],
    less: [i64; B],
) -> Result<i64, Error> {
    let all = |amounts: &[i64]| amounts.iter().map(|one| i128::from(*one)).sum::<i128>();
    i64::try_from(all(&more) - all(&less)).map_err(|_| Error::TooLarge)
}
