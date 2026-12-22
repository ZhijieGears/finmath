//! Everything together, as those who use it see it.

mod errors;
mod known;
mod office;
mod properties;
mod tables;
mod yearly;

use finmath::*;
use jiff::civil::Date;

/// A decimal from text.
fn d(text: &str) -> Decimal {
    text.parse().unwrap_or_else(|_| panic!("{text}"))
}

/// A date from text.
fn day(text: &str) -> Date {
    text.parse().unwrap_or_else(|_| panic!("{text}"))
}

/// Half up, to the smallest unit.
const CENT: Rounding = Way::HalfUp.to(1);

/// A loan over so many months with one rate and equal instalments, to be changed as a test needs.
fn loan(price: i64, start: &str, first: &str, count: usize, rate: &str) -> Loan {
    let first = day(first);
    Loan {
        price,
        down: 0,
        start: day(start),
        due: Due::Every {
            first,
            step: Step::Months {
                months: 1,
                day: first.day(),
            },
            count,
        },
        rates: vec![Rate {
            from: day(start),
            rate: d(rate),
        }],
        change: None,
        interest: Interest::Periods {
            year: 12,
            broken: Broken::Whole,
        },
        kind: Kind::Equal(Instalment::Exact),
        balloon: 0,
        pauses: vec![],
        events: vec![],
        round_interest: CENT,
        round_instalment: CENT,
    }
}
