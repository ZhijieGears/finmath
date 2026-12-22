//! Depreciation.

use jiff::civil::Date;

use crate::dates::{between, months_later};
use crate::days::Span;
use crate::decimal::Decimal;
use crate::error::Error;
use crate::{Carry, MAX, net, sum, too_many};

/// How much an asset loses, and when.
#[derive(Clone, Debug, PartialEq)]
pub enum Method {
    /// The same each month.
    Straight {
        /// Useful life.
        months: u32,
    },
    /// The same each day, so that a month loses by its days. With [`First::Days`] the life begins on the day itself, else with a month; not with half months.
    Days {
        /// Useful life.
        months: u32,
    },
    /// By what it was used for.
    Use {
        /// What it can do in all its life: kilometres, hours, pieces.
        total: Decimal,
        /// What it did in each month, from the first month on.
        used: Vec<Decimal>,
    },
    /// A part of what is left of the book value.
    Declining {
        /// Useful life.
        months: u32,
        /// How many times the straight rate: 2 is double declining. In a year it loses `factor` × 12 / `months` of its book value.
        factor: Decimal,
        /// How long a rate counts for the same book value.
        pace: Pace,
        /// How it ends.
        then: Then,
    },
    /// Sum of the years' digits: with 4 years 4/10, 3/10, 2/10, 1/10.
    Digits {
        /// Useful life.
        years: u32,
        /// The other way round: 1/10, 2/10, 3/10, 4/10.
        rising: bool,
    },
}

/// When the book value is looked at anew for [`Method::Declining`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pace {
    /// Every 12 months from the first one: each month of a year of use loses the same.
    YearOfUse,
    /// At each beginning of a business year: this is its first month, 1 to 12.
    BusinessYear(i8),
    /// Each month.
    Month,
}

/// How [`Method::Declining`] ends: a part of what is left never comes to nought by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Then {
    /// Straight over the months left, from the first time the book value is looked at anew and that is more.
    Straight,
    /// Straight for so many last months, from the very month they begin with: 24 for the last two years.
    Months(u32),
    /// The last stretch takes the rest.
    Rest,
    /// What is left stays.
    Stays,
}

/// The month depreciation begins with, and how much of it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum First {
    /// The month of the day it is put to use, all of it.
    Same,
    /// The month after.
    Next,
    /// The same month if the day is not later than this, else the month after.
    UpTo(i8),
    /// The same month, by its days from that day on.
    Days,
    /// Half of the same month.
    Half,
    /// As if it were put to use in the middle of the business year with this first month.
    MiddleOfYear(i8),
    /// As if it were put to use in the middle of its quarter in the business year with this first month.
    MiddleOfQuarter(i8),
}

/// How much of the month counts in which it is sold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Last {
    /// All of it.
    Whole,
    /// Nothing.
    None,
    /// Its days up to and with the day of the sale.
    Days,
    /// Half of it.
    Half,
}

/// Something new about an asset during its life, from the beginning of a month on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// Any day of the month.
    pub month: Date,
    /// What is new.
    pub what: What,
}

/// What is new about an asset. What was depreciated before stays as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// It will last for so many months from now on, and this is what will be left. Not for [`Method::Use`].
    Life {
        /// Months from this one on.
        months: u32,
        /// The new residual value.
        residual: i64,
    },
    /// It can do so much from now on, for [`Method::Use`].
    Total {
        /// What it can still do.
        total: Decimal,
        /// The new residual value.
        residual: i64,
    },
    /// The book value is now this one: impaired, or written up.
    Value(i64),
    /// Something was added to it that costs so much.
    Added(i64),
}

/// The end before the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sale {
    /// When it goes.
    pub date: Date,
    /// What it brings, less the costs of selling; 0 if it is scrapped.
    pub price: i64,
    /// How much of that month counts.
    pub last: Last,
}

/// Something that is depreciated.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    /// What it cost.
    pub cost: i64,
    /// What will be left in the end; 0 for nothing.
    pub residual: i64,
    /// The day it is put to use.
    pub start: Date,
    /// How much it loses.
    pub method: Method,
    /// The month it begins with.
    pub first: First,
    /// In order; several in one month are done one after the other.
    pub changes: Vec<Change>,
    /// Sold before its end.
    pub sale: Option<Sale>,
    /// How it is rounded.
    pub carry: Carry,
}

/// A part of a month, what a whole month loses in it, and the loss: both multiplied, but no more than is left to lose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct By {
    /// The part of the month: `over` / `under`.
    pub part: Span,
    /// The book value it is reckoned from: for the straight method what is still to be depreciated.
    pub base: Decimal,
    /// What a whole month loses, not rounded.
    pub month: Decimal,
    /// What is lost: `part` × `month`. Less than that if the residual value is reached before; more in the last month of [`Method::Use`], which takes what is left.
    pub lost: Decimal,
}

/// A month of an [`AssetPlan`].
#[derive(Clone, Debug, PartialEq)]
pub struct AssetRow {
    /// Its first day.
    pub month: Date,
    /// What was added to or taken from the book value at its beginning, by a [`Change`].
    pub change: i64,
    /// Of what it is made: two if a year of use ends within the month.
    pub parts: Vec<By>,
    /// What is lost, not rounded.
    pub exact: Decimal,
    /// The same as it is booked.
    pub amount: i64,
    /// All amounts so far.
    pub total: i64,
    /// The book value after it.
    pub book: i64,
}

/// What came of a [`Sale`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sold {
    /// The book value that goes out.
    pub book: i64,
    /// The price less that; below nought for a loss.
    pub gain: i64,
}

/// What [`depreciate`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetPlan {
    /// Every month.
    pub rows: Vec<AssetRow>,
    /// If it was sold.
    pub sold: Option<Sold>,
}

/// A business year of an [`AssetPlan`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetYear {
    /// The first day of the year.
    pub from: Date,
    /// By changes in it.
    pub change: i64,
    /// What it lost.
    pub amount: i64,
    /// All so far.
    pub total: i64,
    /// The book value at the end.
    pub book: i64,
}

/// Adds the months up to business years, of which this is the first month, 1 to 12.
pub fn years(rows: &[AssetRow], first: i8) -> Result<Vec<AssetYear>, Error> {
    if !(1..=12).contains(&first) {
        return Err(Error::BadInput("first"));
    }
    let mut out: Vec<AssetYear> = Vec::with_capacity(rows.len() / 12 + 2);
    for row in rows {
        let from = months_later(row.month, -year_month(row.month, first), 1)?;
        if out.last().is_none_or(|year| year.from != from) {
            out.push(AssetYear {
                from,
                change: 0,
                amount: 0,
                total: 0,
                book: 0,
            });
        }
        if let Some(year) = out.last_mut() {
            year.change = sum([year.change, row.change])?;
            year.amount = sum([year.amount, row.amount])?;
            year.total = row.total;
            year.book = row.book;
        }
    }
    Ok(out)
}

/// Which month of the business year it is, from 0 on.
fn year_month(date: Date, first: i8) -> i64 {
    i64::from((date.month() - first).rem_euclid(12))
}

/// A stretch of time in months, as parts of one: a month begun on the 10th of 31 days is 22 / 31.
#[derive(Clone, Copy)]
struct Months {
    over: i64,
    under: i64,
}

impl Months {
    fn new(over: i64, under: i64) -> Self {
        Self { over, under }
    }

    fn times(self, amount: Decimal) -> Decimal {
        amount.times(self.over, self.under)
    }

    fn exact(self) -> Decimal {
        Decimal::whole(self.over) / Decimal::whole(self.under)
    }
}

/// How the asset is depreciated since the last change.
struct Now {
    /// Months of life from there on; none for [`Method::Use`].
    life: i64,
    /// Units left for [`Method::Use`].
    total: Decimal,
    residual: Decimal,
    /// The book value, not rounded with [`Carry::Exact`].
    book: Decimal,
    /// What a month loses in this stretch, and from what that was reckoned.
    pace: Option<(Decimal, Decimal)>,
    /// Of a book value, in a month: for [`Method::Declining`].
    rate: Decimal,
    /// Whether it has gone over to straight.
    straight: bool,
}

/// Depreciates an asset month by month, to the end of its life or its sale.
pub fn depreciate(asset: &Asset) -> Result<AssetPlan, Error> {
    let life = check(asset)?;
    let (begin, share) = begin(asset)?;
    let rounding = asset.carry.rounding();
    let exact = matches!(asset.carry, Carry::Exact(_));
    let whole = Decimal::whole;

    // Time is counted in parts of the first month, so that the last one ends to the day.
    let part = share.under;
    let first_day = if asset.first == First::Days {
        asset.start
    } else {
        begin
    };
    let mut now = Now {
        life: life * part,
        total: match &asset.method {
            Method::Use { total, .. } => *total,
            Method::Days { .. } => days(first_day, months_later(first_day, life, first_day.day())?),
            _ => Decimal::ZERO,
        },
        residual: whole(asset.residual),
        book: whole(asset.cost),
        pace: None,
        rate: Decimal::ZERO,
        straight: false,
    };
    now.rate(&asset.method, life);
    let (mut book, mut total) = (asset.cost, 0_i64);
    // The book value after the last change.
    let mut origin = book;
    // Parts of the life that are over, and until the pace is found anew.
    let (mut gone, mut left) = (0_i64, 0_i64);
    let mut changes = asset.changes.iter().peekable();
    let mut rows: Vec<AssetRow> = Vec::with_capacity((life as usize + 1).min(MAX));
    let sale = asset.sale.map(|sale| (months(begin, sale.date), sale));
    let mut at = 0_i64;
    loop {
        let month = months_later(begin, at, 1)?;
        if sale.is_some_and(|(last, _)| at > last) {
            break;
        }
        let mut change = 0;
        while let Some(new) = changes.next_if(|new| months(begin, new.month) == at) {
            // From here on it is reckoned from what stands in the books.
            let before = book;
            now.change(new.what, &mut book, part, &asset.method, month)?;
            change = net([change, book], [before])?;
            (origin, left) = (book, 0);
            if matches!(new.what, What::Life { .. }) {
                gone = 0;
            }
        }
        let long = i64::from(month.days_in_month());
        let used = match &asset.method {
            Method::Days { .. } if now.total.is_zero() => break,
            Method::Days { .. } => {
                let from = if at == 0 {
                    i64::from(first_day.day()) - 1
                } else {
                    0
                };
                let to = match sale.filter(|(last, _)| *last == at).map(|(_, sale)| sale) {
                    Some(sale) if sale.last == Last::None => 0,
                    Some(sale) if sale.last == Last::Days => i64::from(sale.date.day()),
                    _ => long,
                };
                Some(Decimal::whole((to - from).max(0)).min(now.total))
            }
            Method::Use { used, .. } => match used.get(at as usize) {
                Some(used) => Some(*used),
                None => break,
            },
            _ if gone >= now.life => break,
            _ => None,
        };
        let mut room = if at == 0 { share.over } else { part };
        if let Some((last, sale)) = sale.filter(|(last, _)| *last == at) {
            room = sold(room, part, sale, last == 0, asset);
        }

        let mut parts = Vec::with_capacity(1);
        let mut lost = Decimal::ZERO;
        let done;
        if let Some(used) = used {
            let base = now.book - now.residual;
            // It may do more than it was thought to, but has nothing to lose any more.
            // What it does in a whole month, or did in this one.
            let (unit, whole_month) = match asset.method {
                Method::Days { .. } => (used, Decimal::whole(long)),
                _ => (Decimal::ONE, used),
            };
            let month = if now.total.is_more() {
                base * whole_month / now.total
            } else {
                Decimal::ZERO
            };
            let amount = if now.total.is_more() {
                base * used / now.total
            } else {
                Decimal::ZERO
            };
            now.total = now.total - used;
            done = !now.total.is_more();
            lost = if done { base } else { amount };
            now.book = now.book - lost;
            let part = match asset.method {
                Method::Days { .. } => span(unit.money(crate::Way::Down.to(1))?, long),
                _ => span(1, 1),
            };
            parts.push(By {
                part,
                base,
                month: month.sound()?,
                lost: lost.sound()?,
            });
        } else {
            while room > 0 && gone < now.life {
                if left == 0 {
                    left = stretch(&asset.method, gone, now.life, part, room, month);
                    now.find(&asset.method, gone, left, part)?;
                }
                let (pace, base) = now.pace.unwrap_or_default();
                let step = room.min(left).min(now.life - gone);
                let time = Months::new(step, part);
                let amount = time.times(pace).min(now.book - now.residual);
                parts.push(By {
                    part: span(step, part),
                    base: base.sound()?,
                    month: pace.sound()?,
                    lost: amount.sound()?,
                });
                lost = lost + amount;
                now.book = now.book - amount;
                gone += step;
                left -= step;
                room -= step;
            }
            let stays = matches!(
                asset.method,
                Method::Declining {
                    then: Then::Stays,
                    ..
                }
            );
            done = gone >= now.life && !stays;
        }
        let residual = now.residual.money(crate::Way::HalfEven.to(1))?;
        let after = if done {
            // The last month takes what is left over by rounding.
            residual
        } else if exact {
            net([origin], [(whole(origin) - now.book).money(rounding)?])?.max(residual)
        } else {
            net([book], [lost.money(rounding)?])?.max(residual)
        };
        let amount = net([book], [after])?;
        book = after;
        if !exact {
            now.book = whole(book);
        }
        total = sum([total, amount])?;
        rows.push(AssetRow {
            month,
            change,
            parts,
            exact: lost,
            amount,
            total,
            book,
        });
        at += 1;
        too_many("rows", rows.len(), MAX)?;
    }
    if let Some(new) = changes.next() {
        let place = asset.changes.iter().position(|change| change == new);
        return Err(Error::BadEntry("changes", place.unwrap_or_default()));
    }
    let sold = match asset.sale {
        None => None,
        Some(sale) => Some(Sold {
            book,
            gain: net([sale.price], [book])?,
        }),
    };
    Ok(AssetPlan { rows, sold })
}

fn days(from: Date, to: Date) -> Decimal {
    Decimal::whole(between(from, to))
}

fn months(from: Date, to: Date) -> i64 {
    let all = |date: Date| i64::from(date.year()) * 12 + i64::from(date.month());
    all(to) - all(from)
}

/// How many parts of the month count in which it is sold.
fn sold(room: i64, part: i64, sale: Sale, first: bool, asset: &Asset) -> i64 {
    let long = i64::from(sale.date.days_in_month());
    let day = i64::from(sale.date.day());
    let end = match sale.last {
        Last::Whole => return room,
        Last::None => return 0,
        Last::Days => day * part / long,
        Last::Half => part / 2,
    };
    // In the month it was put to use, what was before that day does not count.
    if first && asset.first == First::Days && sale.last == Last::Days {
        return (day - i64::from(asset.start.day()) + 1).max(0) * part / long;
    }
    (end - (part - room)).max(0)
}

/// A part of a month, shortened.
fn span(over: i64, under: i64) -> Span {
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

/// For how long the pace stays the same, in parts of a month; `room` is what is left of this one.
fn stretch(method: &Method, gone: i64, life: i64, part: i64, room: i64, month: Date) -> i64 {
    // The last months that are straight begin a stretch of their own.
    let until = match method {
        Method::Declining {
            then: Then::Months(months),
            ..
        } => life - i64::from(*months) * part - gone,
        _ => 0,
    };
    let whole = match method {
        Method::Declining {
            pace: Pace::Month, ..
        } => room,
        Method::Declining {
            pace: Pace::BusinessYear(first),
            ..
        } => (11 - year_month(month, *first)) * part + room,
        Method::Declining { .. } | Method::Digits { .. } => 12 * part - gone % (12 * part),
        _ => i64::MAX,
    };
    if until > 0 { whole.min(until) } else { whole }
}

impl Now {
    fn rate(&mut self, method: &Method, months: i64) {
        if let Method::Declining { factor, .. } = method {
            self.rate = *factor / Decimal::whole(months);
        }
    }

    /// What a month loses from here on.
    fn find(&mut self, method: &Method, gone: i64, stretch: i64, part: i64) -> Result<(), Error> {
        let left = Months::new(self.life - gone, part);
        let rest = self.book - self.residual;
        let straight = rest / left.exact();
        let own = self.book * self.rate;
        let pace = match method {
            Method::Declining { then, .. } => {
                self.straight |= match then {
                    Then::Straight => straight >= own,
                    Then::Months(months) => self.life - gone <= i64::from(*months) * part,
                    Then::Rest => self.life - gone <= stretch,
                    Then::Stays => false,
                };
                if self.straight { straight } else { own }
            }
            Method::Digits { rising, .. } => {
                // What is left is shared out by the digits that are left: each counts for as long as its year lasts.
                let year = 12 * part;
                let (all, now) = ((self.life + year - 1) / year, gone / year);
                let digit = |year: i64| if *rising { year + 1 } else { all - year };
                let last = all - 1;
                let mut digits = digit(now) * stretch.min(self.life - gone);
                if last > now {
                    let between = last - now - 1;
                    digits += (digit(now + 1) + digit(last - 1)) * between / 2 * year;
                    digits += digit(last) * (self.life - last * year);
                }
                rest * Decimal::whole(digit(now) * part) / Decimal::whole(digits)
            }
            _ => straight,
        };
        let base = match method {
            Method::Declining { .. } if !self.straight => self.book,
            _ => rest,
        };
        self.pace = Some((pace, base));
        pace.sound().map(|_| ())
    }

    fn change(
        &mut self,
        what: What,
        book: &mut i64,
        part: i64,
        method: &Method,
        month: Date,
    ) -> Result<(), Error> {
        match what {
            What::Life { months, residual } => {
                self.life = i64::from(months) * part;
                if matches!(method, Method::Days { .. }) {
                    self.total = days(month, months_later(month, i64::from(months), 1)?);
                }
                self.residual = Decimal::whole(residual);
                self.rate(method, i64::from(months));
                self.straight = false;
            }
            What::Total { total, residual } => {
                self.total = total;
                self.residual = Decimal::whole(residual);
            }
            What::Value(value) => *book = value,
            What::Added(cost) => *book = sum([*book, cost])?,
        }
        self.book = Decimal::whole(*book);
        // What is worth less than was to be left is not depreciated any more.
        self.residual = self.residual.min(self.book);
        Ok(())
    }
}

/// The first month, and how much of it counts.
fn begin(asset: &Asset) -> Result<(Date, Months), Error> {
    let start = asset.start;
    let (day, long) = (i64::from(start.day()), i64::from(start.days_in_month()));
    let one = Months::new(1, 1);
    let (later, share) = match asset.first {
        First::Same => (0, one),
        First::Next => (1, one),
        First::UpTo(last) => (i64::from(start.day() > last), one),
        First::Days => (0, Months::new(long - day + 1, long)),
        First::Half => (0, Months::new(1, 2)),
        First::MiddleOfYear(first) => (6 - year_month(start, first), one),
        First::MiddleOfQuarter(first) => (1 - year_month(start, first) % 3, Months::new(1, 2)),
    };
    // The part of the month it is sold in has to be a whole number of parts, too.
    let times = match asset.sale {
        Some(Sale {
            date,
            last: Last::Days,
            ..
        }) => i64::from(date.days_in_month()),
        Some(Sale {
            last: Last::Half, ..
        }) => 2,
        _ => 1,
    };
    let share = Months::new(share.over * times, share.under * times);
    Ok((months_later(start, later, 1)?, share))
}

fn check(asset: &Asset) -> Result<i64, Error> {
    asset.carry.rounding().check("carry")?;
    if asset.cost <= 0 {
        return Err(Error::BadInput("cost"));
    }
    if asset.residual < 0 || asset.residual > asset.cost {
        return Err(Error::BadInput("residual"));
    }
    let month = |month: i8| (1..=12).contains(&month);
    let fits = match asset.first {
        First::UpTo(day) => (1..=31).contains(&day),
        First::MiddleOfYear(first) | First::MiddleOfQuarter(first) => month(first),
        _ => true,
    };
    if !fits {
        return Err(Error::BadInput("first"));
    }
    let days = matches!(asset.method, Method::Days { .. });
    if days && matches!(asset.first, First::Half | First::MiddleOfQuarter(_)) {
        return Err(Error::BadInput("first"));
    }
    let bad = Err(Error::BadInput("method"));
    let life = match &asset.method {
        Method::Straight { months } | Method::Days { months } => *months,
        Method::Declining {
            months,
            factor,
            pace,
            ..
        } => {
            let more = *factor > Decimal::from(*months);
            if !factor.is_more()
                || more
                || matches!(pace, Pace::BusinessYear(first) if !month(*first))
            {
                return bad;
            }
            *months
        }
        Method::Digits { years, .. } => years.checked_mul(12).ok_or(Error::TooMany("months"))?,
        Method::Use { total, used } => {
            too_many("used", used.len(), MAX)?;
            if !total.is_more() {
                return bad;
            }
            if let Some(at) = used.iter().position(|used| used.is_less()) {
                return Err(Error::BadEntry("used", at));
            }
            1
        }
    };
    if life == 0 {
        return bad;
    }
    too_many("months", life as usize, MAX)?;
    too_many("changes", asset.changes.len(), MAX)?;
    let begin = begin(asset)?.0;
    let mut last = 0;
    let uses = matches!(asset.method, Method::Use { .. });
    for (at, change) in asset.changes.iter().enumerate() {
        let place = months(begin, change.month);
        let fits = match change.what {
            What::Life { months, residual } => {
                let whole = !matches!(asset.method, Method::Digits { .. }) || months % 12 == 0;
                !uses && months > 0 && residual >= 0 && whole
            }
            What::Total { total, residual } => uses && total.is_more() && residual >= 0,
            What::Value(value) => value >= 0,
            What::Added(cost) => cost > 0,
        };
        if place < last.max(1) || !fits {
            return Err(Error::BadEntry("changes", at));
        }
        last = place;
    }
    if let Some(sale) = asset.sale {
        let half = days && sale.last == Last::Half;
        if sale.price < 0 || half || between(asset.start, sale.date) < 0 {
            return Err(Error::BadInput("sale"));
        }
        if let Method::Use { used, .. } = &asset.method {
            let last = months(begin, sale.date) + i64::from(sale.last != Last::None);
            if (used.len() as i64) < last {
                return Err(Error::BadEntry("used", used.len()));
            }
        }
    }
    Ok(i64::from(life))
}
