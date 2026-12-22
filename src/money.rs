//! Payments of the same amount: present and future value, payment, number, rate.

use crate::decimal::{Decimal, Digits, Rounding};
use crate::error::Error;
use crate::flows::{Rates, irr};
use crate::{MAX, too_many};

/// Something now, the same payment each period, and something at the end, together worth nought at a rate: the PV, PMT, FV, NPER and RATE of spreadsheets, with their signs.
///
/// What you get is above nought, what you pay is below. Each of the five is found from the other four: the field with its own name is not looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Annuity {
    /// For one period, not for a year.
    pub rate: Decimal,
    /// How many periods; it need not be a whole number, but for [`Annuity::rate`].
    pub count: Decimal,
    /// Each period.
    pub payment: i64,
    /// Now.
    pub present: i64,
    /// At the end.
    pub future: i64,
    /// Payments come at the beginning of each period, not at its end.
    pub first: bool,
}

impl Annuity {
    /// 1 after all periods, and what payments of 1 are worth then.
    fn grown(&self) -> Result<(Decimal, Decimal), Error> {
        let base = Decimal::ONE + self.rate;
        if !base.is_more() {
            return Err(Error::BadInput("rate"));
        }
        if self.rate.is_zero() {
            return Ok((Decimal::ONE, self.count));
        }
        let whole = self.count.money(crate::Way::Floor.to(1)).ok();
        let whole = whole.filter(|n| Decimal::whole(*n) == self.count);
        let power = match whole.map(|n| (n < 0, u32::try_from(n.unsigned_abs()))) {
            Some((false, Ok(n))) => base.power(n),
            Some((true, Ok(n))) => Decimal::ONE / base.power(n),
            _ => base.raise(self.count),
        };
        let all = (power - Decimal::ONE) / self.rate;
        Ok((power, if self.first { all * base } else { all }))
    }

    /// What is there at the end, as FV.
    pub fn future(&self, rounding: Rounding) -> Result<i64, Error> {
        rounding.check("rounding")?;
        let (power, all) = self.grown()?;
        let sum = Decimal::whole(self.present) * power + Decimal::whole(self.payment) * all;
        (-sum).money(rounding)
    }

    /// What it is all worth now, as PV.
    pub fn present(&self, rounding: Rounding) -> Result<i64, Error> {
        rounding.check("rounding")?;
        let (power, all) = self.grown()?;
        let sum = Decimal::whole(self.payment) * all + Decimal::whole(self.future);
        (-sum / power).money(rounding)
    }

    /// The payment, as PMT.
    pub fn payment(&self, rounding: Rounding) -> Result<i64, Error> {
        rounding.check("rounding")?;
        let (power, all) = self.grown()?;
        if all.is_zero() {
            return Err(Error::BadInput("count"));
        }
        let sum = Decimal::whole(self.present) * power + Decimal::whole(self.future);
        (-sum / all).money(rounding)
    }

    /// How many periods, as NPER. [`Error::BadInput`] with `payment` if no number does it: the payment does not even cover the interest.
    pub fn count(&self, digits: Digits) -> Result<Decimal, Error> {
        digits.check("digits")?;
        let whole = Decimal::whole;
        let base = Decimal::ONE + self.rate;
        if !base.is_more() {
            return Err(Error::BadInput("rate"));
        }
        let bad = Error::BadInput("payment");
        if self.rate.is_zero() {
            if self.payment == 0 {
                return Err(bad);
            }
            let sum = whole(self.present) + whole(self.future);
            return (-sum / whole(self.payment)).round(digits);
        }
        let each = whole(self.payment) * if self.first { base } else { Decimal::ONE };
        let above = each - whole(self.future) * self.rate;
        let under = each + whole(self.present) * self.rate;
        if above.is_zero() || under.is_zero() || above.is_less() != under.is_less() {
            return Err(bad);
        }
        ((above / under).ln() / base.ln()).round(digits)
    }

    /// The rates for one period, as RATE; `count` has to be a whole number above nought.
    pub fn rate(&self, digits: Digits) -> Result<Rates, Error> {
        let count = self.count.money(crate::Way::Down.to(1))?;
        if count < 1 || Decimal::whole(count) != self.count {
            return Err(Error::BadInput("count"));
        }
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        too_many("count", count, MAX - 1)?;
        let mut all = vec![self.payment; count + 1];
        // One place has no payment: the last if they come first, else the first.
        let place = if self.first { count } else { 0 };
        if let Some(none) = all.get_mut(place) {
            *none = 0;
        }
        let mut add = |at: usize, amount: i64| {
            let place = all.get_mut(at).ok_or(Error::TooLarge)?;
            *place = place.checked_add(amount).ok_or(Error::TooLarge)?;
            Ok(())
        };
        add(0, self.present)?;
        add(count, self.future)?;
        irr(&all, digits)
    }
}
