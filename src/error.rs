use std::fmt;

/// Why something could not be reckoned. [`Error::code`] is what programs go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A text that is no decimal number, or one with more than 38 digits.
    BadNumber,
    /// Something that cannot be so, or does not go with the rest: which field.
    BadInput(&'static str),
    /// The same in a list: which one, and at which place from 0.
    BadEntry(&'static str, usize),
    /// More than [`MAX`](crate::MAX) in a list, or more steps than [`MAX_STEPS`](crate::MAX_STEPS): of what.
    TooMany(&'static str),
    /// A number that does not fit: an amount above 9.2 × 10¹⁸, or a power beyond all measure.
    TooLarge,
    /// The payment does not cover the interest, or the dates end before all is repaid: in which row, from 1 on.
    NotRepaid(usize),
    /// No rate makes these payments worth nought.
    NoRate,
    /// More than one rate does, or it cannot be told whether.
    SeveralRates,
    /// More is taken out than is there: which move, from 0 on.
    NotEnough(usize),
}

impl Error {
    /// What it is called: never changes once published.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadNumber => "bad_number",
            Self::BadInput(_) => "bad_input",
            Self::BadEntry(..) => "bad_entry",
            Self::TooMany(_) => "too_many",
            Self::TooLarge => "too_large",
            Self::NotRepaid(_) => "not_repaid",
            Self::NoRate => "no_rate",
            Self::SeveralRates => "several_rates",
            Self::NotEnough(_) => "not_enough",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())?;
        match self {
            Self::BadInput(what) | Self::TooMany(what) => write!(f, ": {what}"),
            Self::BadEntry(what, at) => write!(f, ": {what} {at}"),
            Self::NotRepaid(at) | Self::NotEnough(at) => write!(f, ": {at}"),
            _ => Ok(()),
        }
    }
}

impl std::error::Error for Error {}
