//! Decimal numbers with 38 digits, for rates, quantities and everything not rounded yet.
//!
//! A sum, product or quotient is exact if it fits into 38 digits, else rounded half to even in the last of them. What leaves the range of the exponents, or divides by nought, is no number any more, stays so in everything reckoned with it, and becomes an error where a result is made of it.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::str::FromStr;

use crate::error::Error;

/// Digits kept.
const DIGITS: u32 = 38;
/// Digits that count when a result is rounded: the last ones may be wrong by what was rounded before.
const SURE: u32 = 30;
/// Exponents from `-RANGE` to `RANGE`.
const RANGE: i32 = 50_000_000;
/// The exponent of what is no number.
const NONE: i32 = i32::MAX;

const TEN: [u128; 39] = {
    let mut all = [1_u128; 39];
    let mut n = 1;
    while n < 39 {
        #[allow(clippy::indexing_slicing, reason = "reckoned by the compiler")]
        {
            all[n] = all[n - 1] * 10;
        }
        n += 1;
    }
    all
};

/// 2^(bits of 10^n − 1) / 10^n as a fraction of 2^128, rounded down.
const INVERSE: [u128; 39] = {
    let mut all = [0_u128; 39];
    let mut n = 1;
    #[allow(clippy::indexing_slicing, reason = "reckoned by the compiler")]
    while n < 39 {
        let by = TEN[n];
        // Long division, bit by bit: the rest is always below 10^n, which is below 2^127.
        let mut rest = 1_u128 << (by.ilog2());
        let mut quotient = 0_u128;
        let mut bit = 0;
        while bit < 128 {
            rest *= 2;
            quotient *= 2;
            if rest >= by {
                rest -= by;
                quotient += 1;
            }
            bit += 1;
        }
        all[n] = quotient;
        n += 1;
    }
    all
};

fn ten(n: u32) -> u128 {
    TEN.get(n as usize).copied().unwrap_or(u128::MAX)
}

/// How many digits it has.
fn length(digits: u128) -> u32 {
    // 1233 / 4096 is a little more than the logarithm of 2: right, or one too few.
    let near = ((128 - digits.leading_zeros()) * 1233) >> 12;
    near + u32::from(digits >= ten(near))
}

/// The product, as its upper and lower half.
fn wide(a: u128, b: u128) -> (u128, u128) {
    let low = |n: u128| n & u128::from(u64::MAX);
    let (a1, a0, b1, b0) = (a >> 64, low(a), b >> 64, low(b));
    let bottom = a0 * b0;
    let middle = a1 * b0 + (bottom >> 64);
    let other = a0 * b1 + low(middle);
    (
        a1 * b1 + (middle >> 64) + (other >> 64),
        (other << 64) | low(bottom),
    )
}

/// Divides by 10^n, where the quotient is below 10^39: quotient and rest.
fn by_ten(high: u128, low: u128, n: u32) -> (u128, u128) {
    let by = ten(n);
    if n == 0 {
        return (low, 0);
    }
    let shift = by.ilog2();
    let top = if shift == 0 {
        low
    } else {
        (high << (128 - shift)) | (low >> shift)
    };
    let inverse = INVERSE.get(n as usize).copied().unwrap_or_default();
    // Too small by 2 at most, so the rest is below 3 × 10^38 and fits.
    let mut quotient = wide(top, inverse).0;
    let mut rest = low.wrapping_sub(quotient.wrapping_mul(by));
    while rest >= by {
        rest -= by;
        quotient += 1;
    }
    (quotient, rest)
}

/// Divides by any number, where the quotient is below 2^128: quotient and rest.
fn by_any(high: u128, low: u128, by: u128) -> (u128, u128) {
    if high == 0 {
        return (low / by, low % by);
    }
    if by <= u128::from(u64::MAX) {
        // `high` is below `by`, so each step fits.
        let first = (high << 64) | (low >> 64);
        let second = ((first % by) << 64) | (low & u128::from(u64::MAX));
        return (((first / by) << 64) | (second / by), second % by);
    }
    // Knuth's algorithm D with digits of 64 bits.
    let shift = by.leading_zeros();
    let by = by << shift;
    let (high, low) = if shift == 0 {
        (high, low)
    } else {
        ((high << shift) | (low >> (128 - shift)), low << shift)
    };
    let (by1, by0) = (by >> 64, by & u128::from(u64::MAX));
    let digit = |rest: u128, next: u128| {
        let mut digit = rest / by1;
        let mut left = rest % by1;
        while digit >> 64 != 0 || digit * by0 > ((left << 64) | next) {
            digit -= 1;
            left += by1;
            if left >> 64 != 0 {
                break;
            }
        }
        let rest = (rest << 64)
            .wrapping_add(next)
            .wrapping_sub(digit.wrapping_mul(by));
        (digit, rest)
    };
    let (first, rest) = digit(high, low >> 64);
    let (second, rest) = digit(rest, low & u128::from(u64::MAX));
    ((first << 64) | second, rest >> shift)
}

/// Whether what was cut off makes the last digit one more: half to even.
fn up(quotient: u128, rest: u128, by: u128) -> bool {
    match rest.cmp(&(by - rest)) {
        Ordering::Less => false,
        Ordering::Equal => rest != 0 && quotient % 2 == 1,
        Ordering::Greater => true,
    }
}

/// A decimal number: a rate such as `0.045`, a quantity, an amount that is not rounded yet.
///
/// It is made of text and shown as text. Up to 38 digits are kept: what does not fit into them is rounded half to even in the last one. `+`, `-`, `*` and `/` may be used; what comes of a division by nought is no number any more, nor is anything reckoned with it: it is shown as `?`, compares with nothing, not even itself, and every function answers [`Error::TooLarge`] instead of a result. [`Decimal::good`] tells.
#[derive(Clone, Copy)]
pub struct Decimal {
    less: bool,
    digits: u128,
    exponent: i32,
}

impl Decimal {
    /// 0.
    pub const ZERO: Self = Self::whole(0);
    /// 1.
    pub const ONE: Self = Self::whole(1);

    /// 10⁻³⁴: what is left of the digits after some hundred steps.
    pub(crate) const TINY: Self = Self {
        less: false,
        digits: 1,
        exponent: -34,
    };

    /// 10⁻²⁸ of all that was added up: less than that is nought as well as anything.
    pub(crate) const DIM: Self = Self {
        less: false,
        digits: 1,
        exponent: -28,
    };

    /// 10⁻³⁰ of a number is nothing.
    const DUST: Self = Self {
        less: false,
        digits: 1,
        exponent: -30,
    };

    pub(crate) const fn whole(n: i64) -> Self {
        Self {
            less: n < 0,
            digits: n.unsigned_abs() as u128,
            exponent: 0,
        }
    }

    const BAD: Self = Self {
        less: false,
        digits: 1,
        exponent: NONE,
    };

    fn new(less: bool, mut digits: u128, mut exponent: i32) -> Self {
        if digits == 0 {
            return Self::ZERO;
        }
        if digits == ten(DIGITS) {
            // Rounded up from 38 nines.
            digits = 1;
            exponent += DIGITS as i32;
        }
        if (-RANGE..=RANGE).contains(&exponent) {
            Self {
                less,
                digits,
                exponent,
            }
        } else {
            Self::BAD
        }
    }

    /// Whether it is a number still.
    pub fn good(self) -> bool {
        self.exponent != NONE
    }

    /// Itself, as others may see it: an error if it is no number any more or has more than 1000 digits, nought if it is below 10⁻⁶⁰⁰⁰.
    pub(crate) fn sound(self) -> Result<Self, Error> {
        if !self.good() || self.digits != 0 && self.top() > 1000 {
            Err(Error::TooLarge)
        } else if self.top() < -6000 {
            Ok(Self::ZERO)
        } else {
            Ok(self)
        }
    }

    pub(crate) fn is_zero(self) -> bool {
        self.digits == 0
    }

    /// Below nought.
    pub(crate) fn is_less(self) -> bool {
        self.less && self.digits != 0
    }

    /// Above nought.
    pub(crate) fn is_more(self) -> bool {
        !self.less && self.digits != 0 && self.good()
    }

    /// The smaller one; no number if one of them is none.
    pub(crate) fn min(self, other: Self) -> Self {
        match self.partial_cmp(&other) {
            None => Self::BAD,
            Some(Ordering::Greater) => other,
            Some(_) => self,
        }
    }

    /// The larger one; no number if one of them is none.
    pub(crate) fn max(self, other: Self) -> Self {
        match self.partial_cmp(&other) {
            None => Self::BAD,
            Some(Ordering::Less) => other,
            Some(_) => self,
        }
    }

    pub(crate) fn abs(self) -> Self {
        Self {
            less: false,
            ..self
        }
    }

    /// Less another one; nought if the difference is only what 38 digits could not hold.
    pub(crate) fn minus(self, other: Self) -> Self {
        let left = self - other;
        let dust = self.abs().max(other.abs()) * Self::DUST;
        if left.good() && left.abs() <= dust {
            Self::ZERO
        } else {
            left
        }
    }

    /// Times a fraction, divided once at the end, so that it is exact where it can be.
    pub(crate) fn times(self, over: i64, under: i64) -> Self {
        self * Self::whole(over) / Self::whole(under)
    }

    /// To the power of a whole number.
    pub(crate) fn power(self, mut n: u32) -> Self {
        let mut all = Self::ONE;
        let mut square = self;
        while n > 0 {
            if n & 1 == 1 {
                all = all * square;
            }
            n >>= 1;
            if n > 0 {
                square = square * square;
            }
        }
        all
    }

    /// To the power of any number; the base has to be above nought.
    pub(crate) fn raise(self, n: Self) -> Self {
        if n.is_zero() {
            return Self::ONE;
        }
        (self.ln() * n).exp()
    }

    /// Near enough to begin with.
    pub(crate) fn rough(self) -> f64 {
        if !self.good() {
            return f64::NAN;
        }
        // In two steps, so that a small one is not lost on the way.
        let half = self.exponent / 2;
        let size = self.digits as f64 * 10_f64.powi(half) * 10_f64.powi(self.exponent - half);
        if self.less { -size } else { size }
    }

    /// Of a floating point number, with about the 17 digits it has.
    pub(crate) fn of_rough(n: f64) -> Self {
        if !n.is_finite() {
            return Self::BAD;
        }
        if n == 0.0 {
            return Self::ZERO;
        }
        let top = n.abs().log10().floor() as i32;
        if top < -290 {
            return Self::ZERO;
        }
        // In two steps, so that neither leaves the range.
        let half = (16 - top) / 2;
        let size = n.abs() * 10_f64.powi(half) * 10_f64.powi(16 - top - half);
        Self::new(n < 0.0, size.round() as u128, top - 16)
    }

    /// e to the power of it.
    pub(crate) fn exp(self) -> Self {
        if !self.good() || self.rough().abs() > 1e8 {
            return Self::BAD;
        }
        // e^x = 10^n × (e^(rest / 256))^256.
        let n = (self.rough() / std::f64::consts::LN_10).round() as i32;
        let rest = self - LN_TEN * Self::whole(i64::from(n));
        let part = rest / Self::whole(256);
        let mut all = Self::ONE;
        let mut term = Self::ONE;
        for k in 1..40 {
            term = term * part / Self::whole(k);
            if term.is_zero() || term.top() < -40 {
                break;
            }
            all = all + term;
        }
        for _ in 0..8 {
            all = all * all;
        }
        Self::new(false, all.digits, all.exponent.saturating_add(n))
    }

    /// The natural logarithm; no number for nought and below.
    pub(crate) fn ln(self) -> Self {
        if !self.is_more() {
            return Self::BAD;
        }
        // self = m × 10^n with m from about 0.3 to 3.
        let mut n = self.exponent + length(self.digits) as i32 - 1;
        let mut m = Self {
            exponent: self.exponent - n,
            ..self
        };
        if m.rough() > 3.0 {
            n += 1;
            m.exponent -= 1;
        }
        // Halley's step triples the digits that are right: 16 become 48.
        let first = Self::of_rough(m.rough().ln());
        let near = first.exp();
        let two = Self::whole(2);
        first + two * (m - near) / (m + near) + LN_TEN * Self::whole(i64::from(n))
    }

    /// Where its first digit stands: 0 for ones, -1 for tenths.
    fn top(self) -> i32 {
        self.exponent + length(self.digits) as i32 - 1
    }

    /// With the digits that are sure.
    pub(crate) fn settled(self) -> Self {
        let long = length(self.digits);
        if long <= SURE || !self.good() {
            return self;
        }
        let cut = long - SURE;
        let (digits, rest) = by_ten(0, self.digits, cut);
        let digits = digits + u128::from(up(digits, rest, ten(cut)));
        Self::new(self.less, digits, self.exponent + cut as i32)
    }

    /// How many times `to` it is with the point moved to the right by `behind`, rounded: whether it is below nought, and the size.
    ///
    /// Everything that is rounded goes through here.
    fn multiples(self, way: Way, behind: i32, to: u128) -> Result<(bool, u128), Error> {
        if !self.good() {
            return Err(Error::TooLarge);
        }
        let n = self.settled();
        let exponent = n.exponent + behind;
        // How many halves of the smallest unit, and whether that is all.
        let (halves, all) = if exponent >= 0 {
            if exponent > DIGITS as i32 {
                return Err(Error::TooLarge);
            }
            let whole = n.digits.checked_mul(ten(exponent as u32));
            let halves = whole.and_then(|whole| whole.checked_mul(2));
            (halves.ok_or(Error::TooLarge)?, true)
        } else if exponent.unsigned_abs() > DIGITS {
            (0, n.digits == 0)
        } else {
            let cut = exponent.unsigned_abs();
            let (whole, rest) = by_ten(0, n.digits, cut);
            let half = ten(cut) / 2;
            (
                whole * 2 + u128::from(rest >= half),
                rest == 0 || rest == half,
            )
        };
        // The same in halves of `to`.
        let (halves, all) = if to == 1 {
            (halves, all)
        } else {
            (halves / to, all && halves % to == 0)
        };
        let (whole, half) = (halves / 2, halves % 2 == 1);
        let exact = all && !half;
        let more = match way {
            _ if exact => false,
            Way::Up => true,
            Way::Down => false,
            Way::Ceiling => !self.less,
            Way::Floor => self.less,
            // Exactly in the middle.
            Way::HalfUp if all => true,
            Way::HalfDown if all => false,
            Way::HalfEven if all => whole % 2 == 1,
            Way::HalfUp | Way::HalfDown | Way::HalfEven => half,
        };
        Ok((self.less, whole + u128::from(more)))
    }

    /// Rounded to so many digits behind the point.
    pub fn round(self, digits: Digits) -> Result<Self, Error> {
        digits.check("digits")?;
        let (less, n) = self.multiples(digits.way, i32::from(digits.digits), 1)?;
        if n >= ten(DIGITS) {
            return Err(Error::TooLarge);
        }
        Ok(Self::new(less, n, -i32::from(digits.digits)))
    }

    /// Rounded to an amount in the smallest unit: 12.5 is twelve cents and a half.
    pub fn money(self, rounding: Rounding) -> Result<i64, Error> {
        rounding.check("rounding")?;
        let (less, n) = self.multiples(rounding.way, 0, rounding.to.unsigned_abs().into())?;
        let size = i128::try_from(n)
            .ok()
            .and_then(|n| n.checked_mul(rounding.to.into()))
            .ok_or(Error::TooLarge)?;
        i64::try_from(if less { -size } else { size }).map_err(|_| Error::TooLarge)
    }
}

const LN_TEN: Decimal = Decimal {
    less: false,
    digits: 23_025_850_929_940_456_840_179_914_546_843_642_076,
    exponent: -37,
};

impl Neg for Decimal {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            less: !self.less && self.digits != 0,
            ..self
        }
    }
}

impl Add for Decimal {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        if !self.good() || !other.good() {
            return Self::BAD;
        }
        if self.digits == 0 {
            return other;
        }
        if other.digits == 0 {
            return self;
        }
        let (mut a, mut b) = if self.exponent >= other.exponent {
            (self, other)
        } else {
            (other, self)
        };
        // What of the smaller one lies below the last digit of the other: `rest` / `by`.
        let (mut rest, mut cut) = (0, 0);
        if a.exponent != b.exponent {
            let gap = (a.exponent - b.exponent) as u32;
            let room = (DIGITS - length(a.digits)).min(gap);
            a.digits *= ten(room);
            a.exponent -= room as i32;
            cut = gap - room;
            if cut > DIGITS {
                // Less than a tenth of the last digit: only seen if one is taken from 1000…, which then has a digit fewer.
                let seen = cut == DIGITS + 1 && b.digits > ten(DIGITS) / 2;
                if seen && a.less != b.less && a.digits == ten(DIGITS - 1) {
                    return Self::new(a.less, ten(DIGITS) - 1, a.exponent - 1);
                }
                return a;
            }
            (b.digits, rest) = by_ten(0, b.digits, cut);
        }
        if a.less == b.less {
            let digits = a.digits + b.digits;
            if digits < ten(DIGITS) {
                let digits = digits + u128::from(up(digits, rest, ten(cut)));
                return Self::new(a.less, digits, a.exponent);
            }
            // One digit more: the last one goes, together with the rest.
            let last = digits % 10;
            let more = last > 5 || last == 5 && (rest > 0 || digits / 10 % 2 == 1);
            return Self::new(a.less, digits / 10 + u128::from(more), a.exponent + 1);
        }
        if rest == 0 {
            return if a.digits >= b.digits {
                Self::new(a.less, a.digits - b.digits, a.exponent)
            } else {
                Self::new(b.less, b.digits - a.digits, a.exponent)
            };
        }
        // Here `a` has 38 digits, or 37 at least, and is the larger one.
        let digits = a.digits - b.digits;
        if digits > ten(DIGITS - 1) {
            let left = ten(cut) - rest;
            let digits = digits - 1;
            let digits = digits + u128::from(up(digits, left, ten(cut)));
            return Self::new(a.less, digits, a.exponent);
        }
        // One digit fewer: the next one comes from the rest.
        let (next, rest) = by_ten(0, rest, cut - 1);
        let digits = digits * 10 - next;
        if rest == 0 {
            return Self::new(a.less, digits, a.exponent - 1);
        }
        let digits = digits - 1;
        let digits = digits + u128::from(up(digits, ten(cut - 1) - rest, ten(cut - 1)));
        Self::new(a.less, digits, a.exponent - 1)
    }
}

impl Sub for Decimal {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Mul for Decimal {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        if !self.good() || !other.good() {
            return Self::BAD;
        }
        let less = self.less != other.less;
        let exponent = self.exponent + other.exponent;
        let (high, low) = wide(self.digits, other.digits);
        if high == 0 && low < ten(DIGITS) {
            return Self::new(less, low, exponent);
        }
        // One of the two lengths: the product has as many digits as both together, or one less.
        let mut cut = length(self.digits) + length(other.digits) - DIGITS;
        let (mut digits, mut rest) = by_ten(high, low, cut);
        if digits < ten(DIGITS - 1) {
            cut -= 1;
            (digits, rest) = by_ten(high, low, cut);
        }
        digits += u128::from(up(digits, rest, ten(cut)));
        Self::new(less, digits, exponent + cut as i32)
    }
}

impl Div for Decimal {
    type Output = Self;
    fn div(self, by: Self) -> Self {
        if !self.good() || !by.good() || by.digits == 0 {
            return Self::BAD;
        }
        if self.digits == 0 {
            return Self::ZERO;
        }
        // Both as if they had 38 digits: then the quotient has 38 with 37 or 38 noughts added.
        let grow = DIGITS - length(self.digits);
        let digits = self.digits * ten(grow);
        let long = length(by.digits);
        let more = if digits >= by.digits * ten(DIGITS - long) {
            long - 1
        } else {
            long
        };
        let (high, low) = wide(digits, ten(more));
        let (mut quotient, rest) = by_any(high, low, by.digits);
        let mut exponent = self.exponent - by.exponent - grow as i32 - more as i32;
        quotient += u128::from(up(quotient, rest, by.digits));
        if rest == 0 {
            // It came out even: without the noughts, so that what follows is exact, too.
            for n in [16, 8, 4, 2, 1] {
                if quotient % ten(n) == 0 {
                    quotient /= ten(n);
                    exponent += n as i32;
                }
            }
        }
        Self::new(self.less != by.less, quotient, exponent)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Decimal {
    /// By size. What is no number any more is neither less, nor equal, nor more than anything, itself included, as with floating point numbers.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        if !self.good() || !other.good() {
            return None;
        }
        let sign = |n: &Self| i32::from(n.is_more()) - i32::from(n.is_less());
        let (a, b) = (sign(self), sign(other));
        if a != b || a == 0 {
            return Some(a.cmp(&b));
        }
        let size = self.top().cmp(&other.top()).then_with(|| {
            // The same place of the first digit: with noughts both have 38 digits.
            let full = |n: &Self| n.digits * ten(DIGITS - length(n.digits));
            full(self).cmp(&full(other))
        });
        Some(if a < 0 { size.reverse() } else { size })
    }
}

impl Default for Decimal {
    fn default() -> Self {
        Self::ZERO
    }
}

impl From<i64> for Decimal {
    fn from(n: i64) -> Self {
        Self::whole(n)
    }
}

impl From<i32> for Decimal {
    fn from(n: i32) -> Self {
        Self::whole(i64::from(n))
    }
}

impl From<u32> for Decimal {
    fn from(n: u32) -> Self {
        Self::whole(i64::from(n))
    }
}

impl FromStr for Decimal {
    type Err = Error;

    /// `12`, `-0.045`, `1.5e-3`: a sign, digits, a point, an exponent; up to 38 digits without noughts at both ends, exponents to 1000.
    fn from_str(text: &str) -> Result<Self, Error> {
        let bad = Error::BadNumber;
        let (less, size) = match text.strip_prefix('-') {
            Some(size) => (true, size),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (size, power) = match size.split_once(['e', 'E']) {
            Some((size, power)) => {
                let digits = power.strip_prefix(['-', '+']).unwrap_or(power);
                if digits.is_empty()
                    || digits.len() > 4
                    || !digits.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(bad);
                }
                (size, power.parse::<i32>().map_err(|_| Error::BadNumber)?)
            }
            None => (size, 0),
        };
        let (whole, part) = size.split_once('.').unwrap_or((size, ""));
        if whole.is_empty() || (size.len() > whole.len() && part.is_empty()) || size.len() > 1000 {
            return Err(bad);
        }
        let mut digits = 0_u128;
        // Noughts are only counted until another digit comes.
        let mut noughts = 0_u32;
        for byte in whole.bytes().chain(part.bytes()) {
            match byte {
                b'0' => noughts += 1,
                b'1'..=b'9' => {
                    if digits == 0 {
                        noughts = 0;
                    }
                    let long = length(digits) + noughts + 1;
                    if long > DIGITS {
                        return Err(bad);
                    }
                    digits = digits * ten(noughts + 1) + u128::from(byte - b'0');
                    noughts = 0;
                }
                _ => return Err(bad),
            }
        }
        let exponent = power - part.len() as i32 + noughts as i32;
        if digits != 0 && !(-1000..=1000).contains(&exponent) {
            return Err(Error::BadNumber);
        }
        Ok(Self::new(less && digits != 0, digits, exponent))
    }
}

/// Noughts written out at most; beyond that a number is shown with an exponent.
const NOUGHTS: i32 = 1000;

impl fmt::Display for Decimal {
    /// Without an exponent, and without noughts at the end: `0.045`. More than 1000 noughts are shown as `1.5e-1200`.
    ///
    /// `{:.2}` shows at least 2 digits behind the point; it never rounds. Width, alignment, `+` and `0` are as with other numbers.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.good() {
            return f.pad_integral(true, "", "?");
        }
        let mut digits = self.digits;
        let mut exponent = if digits == 0 { 0 } else { self.exponent };
        while exponent < 0 && digits.is_multiple_of(10) {
            digits /= 10;
            exponent += 1;
        }
        let mut text = digits.to_string();
        let put = |text: &mut String, noughts: usize| {
            text.extend(std::iter::repeat_n('0', noughts));
        };
        if exponent > NOUGHTS || exponent < -NOUGHTS - DIGITS as i32 {
            while digits.is_multiple_of(10) {
                digits /= 10;
                exponent += 1;
            }
            text = digits.to_string();
            exponent += text.len() as i32 - 1;
            if text.len() > 1 {
                text.insert(1, '.');
            }
            text += &format!("e{exponent}");
        } else {
            let behind = exponent.min(0).unsigned_abs() as usize;
            put(&mut text, exponent.max(0) as usize);
            if text.len() <= behind {
                let mut all = String::with_capacity(behind + 2);
                put(&mut all, behind + 1 - text.len());
                text = all + &text;
            }
            let least = f.precision().unwrap_or(0);
            if behind.max(least) > 0 {
                text.insert(text.len() - behind, '.');
                put(&mut text, least.saturating_sub(behind));
            }
        }
        f.pad_integral(!self.is_less(), "", &text)
    }
}

impl fmt::Debug for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// How the part that is cut off is settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// To the nearest; the middle away from nought: 2.5 is 3, -2.5 is -3.
    HalfUp,
    /// To the nearest; the middle to the even one: 2.5 is 2, 3.5 is 4.
    HalfEven,
    /// To the nearest; the middle towards nought: 2.5 is 2, -2.5 is -2.
    HalfDown,
    /// Away from nought: 2.1 is 3, -2.1 is -3.
    Up,
    /// Towards nought: 2.9 is 2, -2.9 is -2.
    Down,
    /// Never less than it was: 2.1 is 3, -2.9 is -2.
    Ceiling,
    /// Never more than it was: 2.9 is 2, -2.1 is -3.
    Floor,
}

impl Way {
    /// For amounts: to a multiple of so many of the smallest unit. 1 is to the cent, 5 to five of them, 100 to whole euros.
    pub const fn to(self, to: i64) -> Rounding {
        Rounding { way: self, to }
    }

    /// For rates, quantities and prices: to so many digits behind the point.
    pub const fn digits(self, digits: u8) -> Digits {
        Digits { way: self, digits }
    }
}

/// How an amount is rounded, made by [`Way::to`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rounding {
    /// Up, down or to the nearest.
    pub way: Way,
    /// To a multiple of so many of the smallest unit, 1 at least.
    pub to: i64,
}

/// How any other number is rounded, made by [`Way::digits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Digits {
    /// Up, down or to the nearest.
    pub way: Way,
    /// Digits behind the point, 20 at most.
    pub digits: u8,
}
