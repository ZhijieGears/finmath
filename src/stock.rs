//! What stock cost, and what is taken out of it.

use std::collections::VecDeque;

use crate::decimal::{Decimal, Digits, Rounding};
use crate::error::Error;
use crate::{MAX, sum, too_many};

/// Goods that came in together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// How many, or how much: above nought.
    pub quantity: Decimal,
    /// What all of them cost.
    pub cost: i64,
}

/// Something that came in or went out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// It came in, with its cost.
    In(Layer),
    /// So much went out; 0 for nothing.
    Out(Decimal),
}

/// Which cost goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StockMethod {
    /// First in, first out.
    First,
    /// Last in, first out, of what is there when it goes out.
    Last,
    /// The average of what is there at that moment.
    Moving {
        /// The cost of one is rounded first; `None`: it is not.
        unit: Option<Digits>,
    },
    /// The average of what was there and all that came in, for one period, mostly a month: the moves are those of the period.
    Period {
        /// The cost of one is rounded first; `None`: it is not.
        unit: Option<Digits>,
    },
}

/// Something taken out, for one cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken {
    /// Which move it came in with; `None` if it was there in the beginning, or for an average.
    pub from: Option<usize>,
    /// How much.
    pub quantity: Decimal,
    /// What one cost, in the smallest unit; rounded only if that was asked for.
    pub unit: Decimal,
    /// Quantity times that, not rounded.
    pub exact: Decimal,
    /// What it cost.
    pub cost: i64,
}

/// What a [`Move`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct StockRow {
    /// What came in or went out.
    pub cost: i64,
    /// What was taken; empty if it came in.
    pub taken: Vec<Taken>,
    /// How much is there now.
    pub quantity: Decimal,
    /// What that cost. For [`StockMethod::Period`] it is the quantity at the average of the period, and in the last row what is left.
    pub value: i64,
}

/// What [`stock`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    /// Each move.
    pub rows: Vec<StockRow>,
    /// What is there in the end, the oldest first; one layer for the averages. Give it as `opening` for the next period.
    pub left: Vec<Layer>,
}

/// What each thing cost that went out, and what is left.
///
/// Costs are rounded for each layer that something is taken from. Whoever takes the last of a layer, or of all, takes what is left of its cost, too.
pub fn stock(
    opening: &[Layer],
    moves: &[Move],
    method: StockMethod,
    rounding: Rounding,
) -> Result<Stock, Error> {
    rounding.check("rounding")?;
    too_many("opening", opening.len(), MAX)?;
    too_many("moves", moves.len(), MAX)?;
    let fine = |layer: &Layer| layer.quantity.is_more() && layer.cost >= 0;
    if let Some(at) = opening.iter().position(|layer| !fine(layer)) {
        return Err(Error::BadEntry("opening", at));
    }
    let fits = |step: &Move| match step {
        Move::In(layer) => fine(layer),
        Move::Out(quantity) => quantity.good() && !quantity.is_less(),
    };
    if let Some(at) = moves.iter().position(|step| !fits(step)) {
        return Err(Error::BadEntry("moves", at));
    }
    match method {
        StockMethod::First | StockMethod::Last => {
            layers(opening, moves, method == StockMethod::First, rounding)
        }
        StockMethod::Moving { unit } => average(opening, moves, unit, None, rounding),
        StockMethod::Period { unit } => {
            let ins = moves.iter().filter_map(|step| match step {
                Move::In(layer) => Some(layer),
                Move::Out(_) => None,
            });
            let all = together(opening.iter().chain(ins))?;
            average(opening, moves, unit, Some(all), rounding)
        }
    }
}

fn together<'a>(layers: impl Iterator<Item = &'a Layer>) -> Result<Layer, Error> {
    let mut all = Layer {
        quantity: Decimal::ZERO,
        cost: 0,
    };
    for layer in layers {
        all.quantity = all.quantity + layer.quantity;
        all.cost = sum([all.cost, layer.cost])?;
    }
    all.quantity.sound()?;
    Ok(all)
}

fn layers(
    opening: &[Layer],
    moves: &[Move],
    oldest: bool,
    rounding: Rounding,
) -> Result<Stock, Error> {
    // Every layer with where it came from, what is left of it, and what one cost.
    let unit = |layer: &Layer| Decimal::whole(layer.cost) / layer.quantity;
    let mut layers: VecDeque<(Option<usize>, Layer, Decimal)> = opening
        .iter()
        .map(|layer| (None, *layer, unit(layer)))
        .collect();
    let mut there = together(opening.iter())?;
    let mut rows = Vec::with_capacity(moves.len());
    for (at, step) in moves.iter().enumerate() {
        let mut taken = Vec::new();
        let cost = match step {
            Move::In(layer) => {
                layers.push_back((Some(at), *layer, unit(layer)));
                there = together([&there, layer].into_iter())?;
                layer.cost
            }
            Move::Out(quantity) => {
                let mut open = *quantity;
                there.quantity = there.quantity.minus(open);
                if there.quantity.is_less() {
                    return Err(Error::NotEnough(at));
                }
                while open.is_more() {
                    let next = if oldest {
                        layers.front_mut()
                    } else {
                        layers.back_mut()
                    };
                    let Some((from, layer, unit)) = next else {
                        return Err(Error::NotEnough(at));
                    };
                    let part = open.min(layer.quantity);
                    let exact = part * *unit;
                    let left = layer.quantity.minus(part);
                    let all = left.is_zero();
                    let cost = if all {
                        layer.cost
                    } else {
                        exact.money(rounding)?.min(layer.cost)
                    };
                    taken.push(Taken {
                        from: *from,
                        quantity: part,
                        unit: *unit,
                        exact,
                        cost,
                    });
                    layer.quantity = left;
                    layer.cost -= cost;
                    open = open.minus(part);
                    if all && oldest {
                        layers.pop_front();
                    } else if all {
                        layers.pop_back();
                    }
                }
                let cost = sum(taken.iter().map(|one| one.cost))?;
                there.cost -= cost;
                cost
            }
        };
        rows.push(StockRow {
            cost,
            taken,
            quantity: there.quantity,
            value: there.cost,
        });
    }
    Ok(Stock {
        rows,
        left: layers.into_iter().map(|(_, layer, _)| layer).collect(),
    })
}

fn average(
    opening: &[Layer],
    moves: &[Move],
    digits: Option<Digits>,
    all: Option<Layer>,
    rounding: Rounding,
) -> Result<Stock, Error> {
    if let Some(digits) = digits {
        digits.check("unit")?;
    }
    let unit = |layer: &Layer| {
        let unit = Decimal::whole(layer.cost) / layer.quantity;
        digits.map_or(Ok(unit), |digits| unit.round(digits))
    };
    let mut there = together(opening.iter())?;
    let mut now = match all.as_ref().unwrap_or(&there) {
        layer if layer.quantity.is_zero() => Decimal::ZERO,
        layer => unit(layer)?,
    };
    // For a period: what is not taken out yet of all there is in it.
    let mut open = all;
    let last_in = moves.iter().rposition(|step| matches!(step, Move::In(_)));
    let mut rows = Vec::with_capacity(moves.len());
    for (at, step) in moves.iter().enumerate() {
        let mut taken = Vec::new();
        let cost = match step {
            Move::In(layer) => {
                there = together([&there, layer].into_iter())?;
                if open.is_none() {
                    now = unit(&there)?;
                }
                layer.cost
            }
            Move::Out(quantity) => {
                let left = there.quantity.minus(*quantity);
                if left.is_less() {
                    return Err(Error::NotEnough(at));
                }
                let exact = *quantity * now;
                let pool = open.as_mut().unwrap_or(&mut there);
                pool.quantity = pool.quantity.minus(*quantity);
                let cost = if pool.quantity.is_zero() {
                    pool.cost
                } else {
                    exact.money(rounding)?.min(pool.cost)
                };
                pool.cost -= cost;
                there.quantity = left;
                if quantity.is_more() {
                    taken.push(Taken {
                        from: None,
                        quantity: *quantity,
                        unit: now,
                        exact,
                        cost,
                    });
                }
                cost
            }
        };
        let value = match open {
            // Nothing more comes in: what is left is known to the last cent.
            Some(open) if Some(at) >= last_in => {
                there.cost = open.cost;
                open.cost
            }
            Some(_) => (there.quantity * now).money(rounding)?,
            None => there.cost,
        };
        rows.push(StockRow {
            cost,
            taken,
            quantity: there.quantity,
            value,
        });
    }
    Ok(Stock {
        rows,
        left: Vec::from_iter(there.quantity.is_more().then_some(there)),
    })
}
