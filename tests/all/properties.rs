//! What has to be so whatever is put in, with numbers made by chance.

use finmath::*;
use jiff::civil::{Date, date};

use crate::{CENT, d, loan};

/// Numbers by chance, the same every time (SplitMix64).
///
/// The second one says whether anything may come, or only what is usual.
struct Chance(u64, bool);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn within(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high - low + 1) as u64) as i64
    }

    fn one<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())].clone()
    }

    fn date(&mut self) -> Date {
        date(
            self.within(2000, 2040) as i16,
            self.within(1, 12) as i8,
            self.within(1, 28) as i8,
        )
    }

    /// Mostly a number as it is used, sometimes one nobody would think of.
    fn amount(&mut self) -> i64 {
        if !self.1 {
            return self.within(1, 10_000_000);
        }
        match self.below(12) {
            0 => 0,
            1 => i64::MAX - self.within(0, 3),
            2 => i64::MIN + self.within(0, 3),
            3 => self.next() as i64,
            4 => self.within(-3, 3),
            _ => self.within(1, 10_000_000),
        }
    }

    fn decimal(&mut self) -> Decimal {
        if !self.1 {
            return Decimal::from(self.within(0, 5000)) / d("10000");
        }
        match self.below(12) {
            0 => d("0"),
            1 => d("99999999999999999999999999999999999999e999"),
            2 => d("1e-1000"),
            3 => d("-0.9999999999999999999999"),
            4 => Decimal::from(self.next() as i64),
            5 => d("1") / d("0"),
            6 => d("-1"),
            _ => Decimal::from(self.within(-500, 5000)) / d("10000"),
        }
    }

    fn small(&mut self) -> u32 {
        if !self.1 {
            return self.one(&[1, 2, 3, 4, 12]);
        }
        self.one(&[0, 1, 1, 2, 3, 7, 12, 24, 360, 100_000, u32::MAX])
    }

    fn day(&mut self) -> Date {
        if !self.1 {
            return date(
                self.within(2024, 2026) as i16,
                self.within(1, 12) as i8,
                self.within(1, 28) as i8,
            );
        }
        match self.below(15) {
            0 => Date::MIN,
            1 => Date::MAX,
            2 => date(2024, 2, 29),
            _ => self.date(),
        }
    }

    fn list<T>(&mut self, most: usize, mut make: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.below(most + 1)).map(|_| make(self)).collect()
    }

    fn rounding(&mut self) -> Rounding {
        if !self.1 {
            return CENT;
        }
        let way = self.one(&[
            Way::HalfUp,
            Way::HalfEven,
            Way::HalfDown,
            Way::Up,
            Way::Down,
            Way::Ceiling,
            Way::Floor,
        ]);
        way.to(self.one(&[1, 1, 1, 1, 5, 100, 0, i64::MAX, -1]))
    }

    fn digits(&mut self) -> Digits {
        if !self.1 {
            return Way::HalfEven.digits(self.within(0, 20) as u8);
        }
        Way::HalfEven.digits(self.one(&[0, 2, 6, 10, 20, 21, 255]))
    }

    fn step(&mut self) -> Step {
        if !self.1 {
            return Step::Months {
                months: self.small(),
                day: 31,
            };
        }
        if self.below(3) == 0 {
            return Step::Days(self.small());
        }
        Step::Months {
            months: self.small(),
            day: self.within(-1, 33) as i8,
        }
    }

    /// How many steps make a year, mostly.
    fn fitting(&mut self, step: Step) -> u32 {
        let year = match step {
            Step::Days(days) => 364_u32.checked_div(days),
            Step::Months { months, .. } => 12_u32.checked_div(months),
        };
        let other = self.small();
        let year = year.unwrap_or(other);
        self.one(&[year, year, year, other])
    }

    fn count(&mut self) -> DayCount {
        let calendar = Calendar::new(&[jiff::civil::Weekday::Sunday], &[self.day()], 252).unwrap();
        let icma = DayCount::ActActIcma {
            coupon: self.day(),
            months: self.small(),
            day: self.within(-1, 33) as i8,
        };
        let end = self.day();
        self.one(&[
            DayCount::Act360,
            DayCount::Act365L { yearly: true },
            DayCount::ActActIsda,
            icma,
            DayCount::ActActAfb,
            DayCount::Thirty360Us,
            DayCount::Thirty360EIsda { end },
            DayCount::Business(calendar),
            DayCount::Whole,
            DayCount::PerDay,
        ])
    }

    fn rates(&mut self) -> Vec<Rate> {
        if !self.1 {
            return vec![Rate {
                from: Date::MIN,
                rate: self.decimal(),
            }];
        }
        let mut all = self.list(4, |c| Rate {
            from: c.day(),
            rate: c.decimal(),
        });
        all.sort_by_key(|rate| rate.from);
        all
    }

    fn event(&mut self) -> Event {
        let amount = self.amount();
        Event {
            date: self.day(),
            amount: self.one(&[
                Extra::Principal(amount),
                Extra::Payment(amount),
                Extra::Lent(amount),
                Extra::All,
            ]),
            then: self.one(&[Adjust::Instalment, Adjust::Term, Adjust::Last]),
        }
    }
}

/// Whether it is an answer; it can be shown, and there is nothing in it that is no number.
fn seen<T: std::fmt::Debug>(made: &Result<T, Error>) -> bool {
    let shown = format!("{made:?}");
    assert!(made.is_err() || !shown.contains('?'), "{shown}");
    made.is_ok()
}

/// Everything that can be put into every function, most of it wrong: an answer or an error, never a crash and never a number that does not add up.
#[test]
fn whatever_is_put_in() {
    // FINMATH_CASES=100000 and --release for a long run.
    let cases = std::env::var("FINMATH_CASES").map_or(1500, |n| n.parse().unwrap());
    let mut c = Chance(
        std::env::var("FINMATH_SEED").map_or(1, |n| n.parse().unwrap()),
        true,
    );
    let mut good = [0; 9];
    for case in 0..cases {
        c.1 = case % 2 == 0;
        let (from, to, how) = (c.day(), c.day(), c.count());
        seen(&count(from, to, &how));
        let _ = dates(from, c.step(), c.below(2000));

        let balances = c.list(3, |c| Balance {
            from: c.day(),
            amount: c.amount(),
        });
        let compound = c.list(3, Chance::day);
        let (digits, rounding) = (c.digits(), c.rounding());
        let each = c.one(&[
            Each::Total(rounding),
            Each::Piece(rounding),
            Each::Day(digits, rounding),
        ]);
        good[0] += seen(&accrue(
            from,
            to,
            &balances,
            &c.rates(),
            &how,
            &compound,
            each,
        )) as u32;

        let (n, years) = (c.small(), c.decimal());
        let quotes = [
            Quote::Effective,
            Quote::Nominal(n),
            Quote::Periodic(n),
            Quote::Continuous,
            Quote::Simple(years),
            Quote::Discount(years),
        ];
        good[1] += seen(&convert(
            c.decimal(),
            c.one(&quotes),
            c.one(&quotes),
            c.digits(),
        )) as u32;

        let flows = c.list(12, |c| Flow {
            date: c.day(),
            amount: c.amount(),
        });
        let amounts: Vec<i64> = flows.iter().map(|flow| flow.amount).collect();
        let (unit, day) = (c.small(), c.within(-1, 33) as i8);
        let unit = c.one(&[
            Unit::Days,
            Unit::Weeks(unit),
            Unit::HalfMonths { day },
            Unit::Months { months: unit, day },
            Unit::Years { day },
        ]);
        let time = c.one(&[Time::Days(how.clone()), Time::Eu(unit), Time::Us(unit)]);
        good[2] += seen(&irr(&amounts, c.digits())) as u32;
        good[3] += seen(&xirr(&flows, &time, c.digits())) as u32;
        seen(&npv(&amounts, c.decimal(), c.rounding()));
        seen(&xnpv(&flows, &time, c.decimal(), c.rounding()));
        seen(&mirr(&amounts, c.decimal(), c.decimal(), c.digits()));
        let one = Annuity {
            rate: c.decimal(),
            count: c.decimal(),
            payment: c.amount(),
            present: c.amount(),
            future: c.amount(),
            first: c.below(2) == 0,
        };
        let _ = (
            one.future(CENT),
            one.present(CENT),
            one.payment(CENT),
            one.count(c.digits()),
        );
        if one.count < d("100") {
            seen(&one.rate(c.digits()));
        }

        let first = if c.1 {
            c.day()
        } else {
            date(2027, c.one(&[1, 3, 5]), 31)
        };
        let step = c.step();
        let year = c.fitting(step);
        let broken = c.one(&[Broken::Whole, Broken::Share, Broken::Days(how.clone())]);
        let what = Loan {
            price: c.amount(),
            down: c.one(&[0, 0, 1, -1]),
            start: from,
            due: if c.below(4) == 0 {
                Due::On(c.list(9, Chance::day))
            } else {
                Due::Every {
                    first,
                    step,
                    count: c.below(60),
                }
            },
            rates: c.rates(),
            change: c.one(&[
                None,
                Some(RateChange {
                    when: When::Day,
                    then: Adjust::Term,
                }),
                Some(RateChange {
                    when: When::Next,
                    then: Adjust::Instalment,
                }),
            ]),
            interest: match c.below(4) {
                0 => Interest::Days(how.clone()),
                1 => Interest::Flat {
                    year,
                    broken,
                    spread: c.one(&[Spread::Even, Spread::Digits]),
                },
                _ => Interest::Periods { year, broken },
            },
            kind: match c.below(6) {
                0 => Kind::EqualPrincipal,
                1 => Kind::InterestOnly,
                2 => Kind::AtEnd {
                    compound: c.below(2) == 0,
                },
                3 => Kind::Equal(Instalment::Given(c.amount())),
                4 => Kind::Equal(Instalment::Standard { year: c.small() }),
                _ => Kind::Equal(Instalment::Exact),
            },
            balloon: c.one(&[0, 0, 0, 100]),
            pauses: c.list(2, |c| Pause {
                first: c.below(5),
                last: c.below(9),
                interest: c.one(&[Paused::Paid, Paused::Added, Paused::Later, Paused::Free]),
            }),
            events: c.list(2, Chance::event),
            round_interest: c.rounding(),
            round_instalment: c.rounding(),
        };
        let made = plan(&what);
        seen(&made);
        if let Ok(plan) = made {
            good[4] += 1;
            check(&plan);
        }

        let months = c.small();
        let method = match c.below(5) {
            0 => Method::Straight { months },
            1 => Method::Days { months },
            2 => Method::Digits {
                years: months,
                rising: c.below(2) == 0,
            },
            3 => Method::Use {
                total: c.decimal(),
                used: c.list(30, Chance::decimal),
            },
            _ => {
                let first = c.within(-1, 13) as i8;
                Method::Declining {
                    months,
                    factor: c.decimal(),
                    pace: c.one(&[Pace::YearOfUse, Pace::Month, Pace::BusinessYear(first)]),
                    then: c.one(&[
                        Then::Straight,
                        Then::Rest,
                        Then::Stays,
                        Then::Months(months),
                    ]),
                }
            }
        };
        let day = c.within(-1, 32) as i8;
        let (life, amount, total) = (c.small(), c.amount(), c.decimal());
        let what = Asset {
            cost: c.amount(),
            residual: c.one(&[0, 0, 5, -1, amount]),
            start: from,
            method,
            first: c.one(&[
                First::Same,
                First::Next,
                First::Days,
                First::Half,
                First::UpTo(day),
                First::MiddleOfYear(day),
                First::MiddleOfQuarter(day),
            ]),
            changes: c.list(2, |c| Change {
                month: c.day(),
                what: c.one(&[
                    What::Life {
                        months: life,
                        residual: 0,
                    },
                    What::Value(amount),
                    What::Added(amount),
                    What::Total { total, residual: 0 },
                ]),
            }),
            sale: c.one(&[
                None,
                None,
                Some(Sale {
                    date: to,
                    price: amount,
                    last: Last::Days,
                }),
                Some(Sale {
                    date: to,
                    price: 0,
                    last: Last::Half,
                }),
            ]),
            carry: c.one(&[Carry::Rounded(rounding), Carry::Exact(rounding)]),
        };
        let made = depreciate(&what);
        seen(&made);
        if let Ok(plan) = made {
            good[5] += 1;
            let mut book = what.cost;
            for row in &plan.rows {
                book += row.change - row.amount;
                assert!(book == row.book && row.amount >= 0 && book >= 0, "{what:?}");
            }
        }

        let payments = c.list(20, Chance::amount);
        let carry = c.one(&[Carry::Rounded(rounding), Carry::Exact(rounding)]);
        let step = c.step();
        let year = c.fitting(step);
        let compound = c.one(&[
            Compound::Nominal(year),
            Compound::Effective(year),
            Compound::Days(how.clone()),
        ]);
        let cost = c.one(&[Cost::Even, Cost::Straight(n)]);
        let what = Lease {
            start: from,
            step,
            payments: payments
                .iter()
                .map(|one| if c.below(3) == 0 { *one } else { 500 })
                .collect(),
            advance: c.below(2) == 0,
            rate: c.decimal(),
            compound: compound.clone(),
            prepaid: 0,
            costs: c.one(&[0, 100, i64::MAX]),
            restoring: 0,
            incentives: c.one(&[0, 100]),
            cost,
            changes: c.list(2, |c| {
                let cut = Cut {
                    asset: c.decimal(),
                    liability: c.one(&[Kept::Share(d("0.5")), Kept::Payments(vec![1, 2])]),
                };
                let new = New {
                    cut: c.one(&[None, Some(cut)]),
                    payments: vec![100; c.below(9)],
                    rate: c.decimal(),
                    cost,
                };
                LeaseChange {
                    period: c.below(9),
                    new: c.one(&[None, Some(new)]),
                    paid: c.one(&[0, amount]),
                }
            }),
            carry,
        };
        let made = lease(&what);
        seen(&made);
        if let Ok(plan) = made {
            good[6] += 1;
            for row in &plan.rows {
                assert_eq!(
                    i128::from(row.opening) + i128::from(row.interest) - i128::from(row.payment),
                    i128::from(row.closing),
                    "{what:?}"
                );
            }
        }
        let mut dated = flows.clone();
        dated.sort_by_key(|flow| flow.date);
        let what = Amortise {
            start: from,
            amount: c.amount(),
            flows: dated,
            rate: c.one(&[None, Some(total)]),
            compound,
            carry,
        };
        seen(&amortise(&what));

        let terms = LateTerms {
            rates: if c.below(2) == 0 {
                LateRates::ByDate(c.rates())
            } else {
                LateRates::ByDays(vec![(0, c.decimal()), (life, d("0.1"))])
            },
            days: how,
            grace: c.one(&[Grace::FromDue(life), Grace::FromEnd(2)]),
            compound: c.list(2, Chance::day),
            limit: c.one(&[None, Some(Limit::Amount(amount)), Some(Limit::Share(total))]),
            fee: c.one(&[
                None,
                Some(Fee::Amount(amount)),
                Some(Fee::More(1, total)),
                Some(Fee::Less(1, total)),
            ]),
            parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal],
            order: c.one(&[Order::Oldest, Order::Parts]),
            rounding: c.rounding(),
        };
        let claims = c.list(3, |c| Claim {
            item: c.small() as usize % 2,
            due: c.day(),
            part: c.one(&[Part::Costs, Part::Interest, Part::Principal]),
            amount: c.amount(),
            bears: true,
        });
        let mut paid = c.list(3, |c| Paid {
            date: c.day(),
            amount: c.amount(),
        });
        paid.sort_by_key(|one| one.date);
        good[7] += seen(&late(&claims, &paid, to, &terms)) as u32;

        let moves = c.list(9, |c| {
            let quantity = c.decimal();
            if c.below(2) == 0 {
                Move::Out(quantity)
            } else {
                Move::In(Layer {
                    quantity,
                    cost: c.amount(),
                })
            }
        });
        let unit = c.one(&[None, Some(digits)]);
        let method = c.one(&[
            StockMethod::First,
            StockMethod::Last,
            StockMethod::Moving { unit },
            StockMethod::Period { unit },
        ]);
        good[8] += seen(&stock(&[], &moves, method, rounding)) as u32;
    }
    // Enough of it has to be right, or this says nothing.
    println!("{good:?} of {cases}");
    assert!(good.iter().all(|n| *n > cases / 1000), "{good:?}");
}

/// Every plan adds up to the last cent.
fn check(plan: &Plan) {
    let sum = |of: fn(&LoanRow) -> i64| {
        plan.rows
            .iter()
            .map(|row| i128::from(of(row)))
            .sum::<i128>()
    };
    let mut before = plan.first;
    for row in &plan.rows {
        assert_eq!(row.opening, before);
        assert_eq!(row.closing, row.opening + row.added - row.principal);
        assert!(
            row.closing >= 0 && row.interest >= 0 && row.waiting >= 0 && row.added >= 0,
            "{row:?}"
        );
        assert!(
            row.kind == RowKind::Lent || row.principal >= 0 && row.payment >= 0,
            "{row:?}"
        );
        before = row.closing;
    }
    let last = plan.rows.last().unwrap();
    assert_eq!((last.closing, last.waiting), (0, 0));
    assert_eq!(
        sum(|row| row.principal) - sum(|row| row.added),
        i128::from(plan.first)
    );
    assert_eq!(
        i128::from(plan.paid),
        i128::from(plan.lent) + i128::from(plan.interest)
    );
}

/// A loan that is paid back as planned is worth nought at its own rate, and in any order of the payments.
#[test]
fn plans_are_worth_nought_at_their_rate() {
    let mut c = Chance(2, false);
    for _ in 0..300 {
        let rate = c.within(1, 3000);
        let count = c.within(2, 120) as usize;
        let what = loan(
            c.within(100_000, 1_000_000_000),
            "2026-01-01",
            "2026-02-01",
            count,
            &format!("{}", Decimal::from(rate) / d("10000")),
        );
        let made = plan(&what).unwrap();
        check(&made);
        let mut flows = made.flows(what.start);
        let amounts: Vec<i64> = flows.iter().map(|flow| flow.amount).collect();
        let found = irr(&amounts, Way::HalfEven.digits(5))
            .unwrap()
            .only()
            .unwrap();
        let wanted = (Decimal::from(rate) / d("120000"))
            .round(Way::HalfEven.digits(5))
            .unwrap();
        // The cents the instalments are rounded to are worth something themselves.
        assert!(
            found - wanted < d("0.00002") && wanted - found < d("0.00002"),
            "{found} {wanted}"
        );

        let time = Time::Days(DayCount::Act365);
        let first = xirr(&flows, &time, Way::HalfEven.digits(12)).unwrap();
        for at in (1..flows.len()).rev() {
            flows.swap(at, c.below(at + 1));
        }
        assert_eq!(
            xirr(&flows, &time, Way::HalfEven.digits(12)).unwrap(),
            first
        );
        // Worth nought at that rate, as nearly as its digits allow.
        let worth = xnpv(&flows, &time, first.only().unwrap(), CENT).unwrap();
        assert!(worth.amount.abs() <= 1, "{worth:?}");
    }
}

/// Twice the balance, or the time cut in two, changes nothing but the size.
#[test]
fn interest_in_parts_is_the_same() {
    let mut c = Chance(3, false);
    for _ in 0..500 {
        let from = c.date();
        let day = |n: i64| from.checked_add(jiff::Span::new().days(n)).unwrap();
        let (a, b) = (c.within(1, 400), c.within(401, 900));
        let amount = c.within(1, 1_000_000_000);
        let rate = [Rate {
            from,
            rate: Decimal::from(c.within(0, 2000)) / d("10000"),
        }];
        let exact = |from, to, amount| {
            let made = accrue(
                from,
                to,
                &[Balance { from, amount }],
                &[Rate { from, ..rate[0] }],
                &DayCount::ActActIsda,
                &[],
                Each::Total(CENT),
            );
            made.unwrap()
                .pieces
                .iter()
                .fold(Decimal::ZERO, |sum, piece| sum + piece.interest)
        };
        let all = exact(from, day(b), amount);
        let parts = exact(from, day(a), amount) + exact(day(a), day(b), amount);
        let twice = exact(from, day(b), 2 * amount);
        let near = |x: Decimal, y: Decimal| x - y < d("1e-20") && y - x < d("1e-20");
        assert!(near(all, parts) && near(all + all, twice));
    }
}

/// Quoted another way and back it is the same rate.
#[test]
fn rates_go_there_and_back() {
    let quotes = [
        Quote::Effective,
        Quote::Nominal(12),
        Quote::Periodic(365),
        Quote::Continuous,
        Quote::Simple(d("0.5")),
        Quote::Discount(d("0.25")),
    ];
    let mut c = Chance(4, false);
    for _ in 0..500 {
        let rate = Decimal::from(c.within(-3000, 8000)) / d("10000");
        let (a, b) = (c.one(&quotes), c.one(&quotes));
        // A periodic rate for a day is not one for a year.
        let rate = if a == Quote::Periodic(365) {
            rate / d("365")
        } else {
            rate
        };
        let rate = rate.round(Way::HalfEven.digits(12)).unwrap();
        let there = convert(rate, a, b, Way::HalfEven.digits(20)).unwrap();
        assert_eq!(
            convert(there, b, a, Way::HalfEven.digits(12)),
            Ok(rate),
            "{a:?} {b:?}"
        );
    }
}

/// Rates that are known because the payments were made from them, two the same among them.
#[test]
fn rates_that_only_touch() {
    let digits = Way::HalfEven.digits(8);
    // (x - 1.1)²: it only touches, which nobody can tell from passing by.
    let double = irr(&[100, -220, 121], digits).unwrap();
    assert_eq!(double.rates, []);
    let (low, high) = double.unsure[0];
    assert!(
        double.unsure.len() == 1
            && low <= d("0.1")
            && high >= d("0.1")
            && high - low < d("0.000001"),
        "{double:?}"
    );
    assert_eq!(double.only(), Err(Error::SeveralRates));
    // (x - 1.1)² + a little: none.
    assert_eq!(
        irr(&[100_000, -220_000, 121_001], digits).unwrap().only(),
        Err(Error::NoRate)
    );
    // (x - 1.1)² - a little: two, near each other.
    assert_eq!(
        irr(&[10_000, -22_000, 12_099], digits).unwrap().rates,
        [d("0.09"), d("0.11")]
    );
    let known = irr(&[-100, 230, -132], digits).unwrap();
    assert_eq!(known.rates, [d("0.1"), d("0.2")]);
}

/// What goes in comes out: nothing of the cost gets lost, whatever the method.
#[test]
fn stock_adds_up() {
    let mut c = Chance(5, false);
    for _ in 0..500 {
        let mut there = 0;
        let mut spent = 0;
        let moves: Vec<Move> = (0..30)
            .map(|_| {
                if there > 0 && c.below(2) == 0 {
                    let quantity = c.within(1, there);
                    there -= quantity;
                    Move::Out(Decimal::from(quantity) / d("7"))
                } else {
                    let (quantity, cost) = (c.within(1, 500), c.within(0, 1_000_000));
                    (there, spent) = (there + quantity, spent + cost);
                    Move::In(Layer {
                        quantity: Decimal::from(quantity) / d("7"),
                        cost,
                    })
                }
            })
            .collect();
        for method in [
            StockMethod::First,
            StockMethod::Last,
            StockMethod::Moving { unit: None },
            StockMethod::Period { unit: None },
        ] {
            let made = stock(&[], &moves, method, CENT).unwrap();
            let out: i64 = made
                .rows
                .iter()
                .filter(|row| !row.taken.is_empty())
                .map(|row| row.cost)
                .sum();
            let left: i64 = made.left.iter().map(|layer| layer.cost).sum();
            assert_eq!(out + left, spent, "{method:?}");
        }
    }
}
