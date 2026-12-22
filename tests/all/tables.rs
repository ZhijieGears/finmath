//! Against values made another way: `tests/files/make.py` says how.

use finmath::*;
use jiff::civil::{Date, Weekday};

use crate::{d, day};

fn way(name: &str) -> Way {
    match name {
        "HalfUp" => Way::HalfUp,
        "HalfEven" => Way::HalfEven,
        "HalfDown" => Way::HalfDown,
        "Up" => Way::Up,
        "Down" => Way::Down,
        "Ceiling" => Way::Ceiling,
        "Floor" => Way::Floor,
        _ => panic!("{name}"),
    }
}

fn list<T>(text: &str, read: impl Fn(&[&str]) -> T) -> Vec<T> {
    if text == "-" {
        return vec![];
    }
    let split = |c| {
        if text.contains(';') {
            c == ';'
        } else {
            c == ','
        }
    };
    text.split(split)
        .map(|one| read(&one.split(':').collect::<Vec<_>>()))
        .collect()
}

fn n<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("{text}"))
}

#[test]
fn numbers() {
    let mut seen = 0;
    for line in include_str!("../files/numbers.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        if part[0] == "money" {
            let rounded = d(part[3]).money(way(part[1]).to(n(part[2])));
            assert_eq!(rounded, Ok(n(part[4])), "{line}");
        } else {
            let (a, b) = (d(part[1]), d(part[2]));
            let all = match part[0] {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                _ => a / b,
            };
            assert_eq!(all, d(part[3]), "{line}: {all}");
            // Shown and read again it is the same.
            assert_eq!(d(&all.to_string()), all);
        }
        seen += 1;
    }
    assert_eq!(seen, 2000);
}

#[test]
fn days() {
    for line in include_str!("../files/days.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let (name, more) = part[0].split_once(':').unwrap_or((part[0], ""));
        let how = match name {
            "Act360" => DayCount::Act360,
            "Act364" => DayCount::Act364,
            "Act365" => DayCount::Act365,
            "Act366" => DayCount::Act366,
            "Act36525" => DayCount::Act36525,
            "Act365L" => DayCount::Act365L {
                yearly: more == "1",
            },
            "NoLeap" => DayCount::NoLeap,
            "ActActIsda" => DayCount::ActActIsda,
            "ActActAfb" => DayCount::ActActAfb,
            "ActActIcma" => {
                let more: Vec<&str> = more.split(':').collect();
                DayCount::ActActIcma {
                    coupon: day(more[0]),
                    months: n(more[1]),
                    day: n(more[2]),
                }
            }
            "Thirty360" => DayCount::Thirty360,
            "Thirty360Us" => DayCount::Thirty360Us,
            "Thirty360E" => DayCount::Thirty360E,
            "Thirty360EIsda" => DayCount::Thirty360EIsda { end: day(more) },
            "Thirty360EPlus" => DayCount::Thirty360EPlus,
            "Thirty365" => DayCount::Thirty365,
            "Whole" => DayCount::Whole,
            "Business" => {
                let holidays: Vec<Date> = more.split(',').map(day).collect();
                let rest = [Weekday::Saturday, Weekday::Sunday];
                DayCount::Business(Calendar::new(&rest, &holidays, 252).unwrap())
            }
            _ => panic!("{name}"),
        };
        let span = count(day(part[1]), day(part[2]), &how).unwrap();
        let years = span.over as f64 / span.under as f64;
        assert!(
            (years - n::<f64>(part[4])).abs() < 1e-13,
            "{line}: {span:?}"
        );
        // The library says 1 day for 1/1, here it is the days there are.
        if name != "Whole" {
            assert_eq!(span.days, n::<i64>(part[3]), "{line}: {span:?}");
        }
    }
}

#[test]
fn converts() {
    let quote = |name: &str, more: &str| match name {
        "Effective" => Quote::Effective,
        "Nominal" => Quote::Nominal(n(more)),
        "Periodic" => Quote::Periodic(n(more)),
        "Continuous" => Quote::Continuous,
        "Simple" => Quote::Simple(d(more)),
        _ => Quote::Discount(d(more)),
    };
    for line in include_str!("../files/converts.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let (from, to) = (quote(part[1], part[2]), quote(part[3], part[4]));
        let rate = convert(d(part[0]), from, to, Way::HalfEven.digits(20));
        let Ok(rate) = rate else {
            panic!("{line}: {rate:?}")
        };
        assert_eq!(rate, d(part[5]), "{line}");
    }
}

#[test]
fn annuities() {
    for line in include_str!("../files/annuities.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let all = Annuity {
            rate: d(part[0]),
            count: d(part[1]),
            payment: n(part[2]),
            present: n(part[3]),
            future: n(part[4]),
            first: part[5] == "1",
        };
        // What does not fit is an error, not a wrong number.
        let wanted = |text: &str| text.parse::<i64>().map_err(|_| Error::TooLarge);
        let round = Way::HalfEven.to(1);
        assert_eq!(all.future(round), wanted(part[6]), "{line}");
        assert_eq!(all.present(round), wanted(part[7]), "{line}");
        assert_eq!(all.payment(round), wanted(part[8]), "{line}");
    }
}

#[test]
fn irrs() {
    for line in include_str!("../files/irrs.txt").lines() {
        let (flows, rates) = line.split_once(' ').unwrap();
        let flows = list(flows, |one| n(one[0]));
        let found = irr(&flows, Way::HalfEven.digits(15)).unwrap();
        assert_eq!(found.rates, list(rates, |one| d(one[0])), "{line}");
        assert_eq!(found.unsure, [], "{line}");
    }
}

#[test]
fn xirrs() {
    for line in include_str!("../files/xirrs.txt").lines() {
        let (flows, rate) = line.split_once(' ').unwrap();
        let flows = list(flows, |one| Flow {
            date: day(one[0]),
            amount: n(one[1]),
        });
        let found = xirr(
            &flows,
            &Time::Days(DayCount::Act365),
            Way::HalfEven.digits(15),
        );
        assert_eq!(found.unwrap().only(), Ok(d(rate)), "{line}");
    }
}

#[test]
fn loans() {
    let (mut refused, mut rows) = (0, 0);
    for line in include_str!("../files/loans.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let then = |name: &str| match name {
            "Instalment" => Adjust::Instalment,
            "Term" => Adjust::Term,
            _ => Adjust::Last,
        };
        let days = if part[11] == "360" {
            DayCount::Act360
        } else {
            DayCount::Act365
        };
        let months: u32 = n(part[4]);
        let rates = list(part[7], |one| Rate {
            from: day(one[0]),
            rate: d(one[1]),
        });
        let what = Loan {
            price: n::<i64>(part[1]) + 777,
            down: 777,
            start: day(part[2]),
            due: Due::Every {
                first: day(part[3]),
                step: Step::Months {
                    months,
                    day: n(part[5]),
                },
                count: n(part[6]),
            },
            change: (rates.len() > 1).then(|| RateChange {
                when: if part[8] == "Day" {
                    When::Day
                } else {
                    When::Next
                },
                then: then(part[9]),
            }),
            rates,
            interest: match part[10] {
                "Days" => Interest::Days(days),
                by => Interest::Periods {
                    year: 12 / months,
                    broken: match by {
                        "PeriodsWhole" => Broken::Whole,
                        "PeriodsShare" => Broken::Share,
                        _ => Broken::Days(days),
                    },
                },
            },
            kind: match part[0] {
                "Exact" => Kind::Equal(Instalment::Exact),
                "Standard" => Kind::Equal(Instalment::Standard { year: 12 / months }),
                "Given" => Kind::Equal(Instalment::Given(n(part[19]))),
                "Principal" => Kind::EqualPrincipal,
                "Interest" => Kind::InterestOnly,
                kind => Kind::AtEnd {
                    compound: kind == "EndCompound",
                },
            },
            balloon: n(part[12]),
            pauses: list(part[13], |one| Pause {
                first: n(one[0]),
                last: n(one[1]),
                interest: match one[2] {
                    "Paid" => Paused::Paid,
                    "Added" => Paused::Added,
                    "Later" => Paused::Later,
                    _ => Paused::Free,
                },
            }),
            events: list(part[14], |one| Event {
                date: day(one[0]),
                amount: match one[1] {
                    "Principal" => Extra::Principal(n(one[2])),
                    "Payment" => Extra::Payment(n(one[2])),
                    "Lent" => Extra::Lent(n(one[2])),
                    _ => Extra::All,
                },
                then: then(one[3]),
            }),
            round_interest: way(part[15]).to(n(part[16])),
            round_instalment: way(part[17]).to(n(part[18])),
        };
        let made = plan(&what);
        if part[20] == "!" {
            assert!(
                matches!(
                    made,
                    Err(Error::NotRepaid(_) | Error::BadEntry("events", _))
                ),
                "{line}: {made:?}"
            );
            refused += 1;
            continue;
        }
        let made = made.unwrap_or_else(|error| panic!("{error}: {line}"));
        let seen: Vec<String> = made
            .rows
            .iter()
            .map(|row| {
                let LoanRow {
                    kind,
                    date,
                    interest,
                    payment,
                    principal,
                    closing,
                    waiting,
                    accrued,
                    ..
                } = row;
                format!(
                    "{kind:?}:{date}:{interest}:{payment}:{principal}:{closing}:{waiting}:{accrued}"
                )
            })
            .collect();
        let wanted: Vec<&str> = part[21].split(';').collect();
        for (at, (a, b)) in seen.iter().zip(&wanted).enumerate() {
            assert_eq!(a, b, "row {at} of {line}\n{:?}", made.levels);
        }
        assert_eq!(seen.len(), wanted.len(), "{line}");
        rows += seen.len();
    }
    assert!(refused > 10 && rows > 5000, "{refused} {rows}");
}

#[test]
fn lates() {
    let kind = |name: &str| match name {
        "Costs" => Part::Costs,
        "Late" => Part::Late,
        "Interest" => Part::Interest,
        _ => Part::Principal,
    };
    for line in include_str!("../files/lates.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let claims = list(part[0], |one| Claim {
            due: day(one[0]),
            part: kind(one[1]),
            amount: n(one[2]),
            bears: one[3] == "1",
            item: n(one[4]),
        });
        let paid = list(part[1], |one| Paid {
            date: day(one[0]),
            amount: n(one[1]),
        });
        let (by, rates) = part[3].split_once('=').unwrap();
        let (grace, days) = part[5].split_once(':').unwrap();
        let terms = LateTerms {
            rates: if by == "date" {
                LateRates::ByDate(list(rates, |one| Rate {
                    from: day(one[0]),
                    rate: d(one[1]),
                }))
            } else {
                LateRates::ByDays(list(rates, |one| (n(one[0]), d(one[1]))))
            },
            days: if part[4] == "isda" {
                DayCount::ActActIsda
            } else {
                DayCount::Act360
            },
            grace: if grace == "due" {
                Grace::FromDue(n(days))
            } else {
                Grace::FromEnd(n(days))
            },
            compound: list(part[6], |one| day(one[0])),
            limit: part[7].split_once(':').map(|(what, most)| match what {
                "share" => Limit::Share(d(most)),
                _ => Limit::Amount(n(most)),
            }),
            fee: part[8].split_once(':').map(|(what, more)| {
                let both: Vec<&str> = more.split(':').collect();
                match what {
                    "amount" => Fee::Amount(n(both[0])),
                    "share" => Fee::Share(d(both[1])),
                    "more" => Fee::More(n(both[0]), d(both[1])),
                    _ => Fee::Less(n(both[0]), d(both[1])),
                }
            }),
            parts: list(part[9], |one| kind(one[0])).try_into().unwrap(),
            order: if part[10] == "oldest" {
                Order::Oldest
            } else {
                Order::Parts
            },
            rounding: way(part[11]).to(1),
        };
        let out =
            late(&claims, &paid, day(part[2]), &terms).unwrap_or_else(|e| panic!("{e}: {line}"));
        let shown = |all: Vec<String>| {
            if all.is_empty() {
                "-".to_owned()
            } else {
                all.join(",")
            }
        };
        let stands =
            |one: &Open| format!("{}:{}:{}:{}", one.amount, one.fee, one.late, one.charged);
        let uses = |one: &Use| {
            format!(
                "{}:{}:{:?}:{}",
                one.payment, one.claim, one.part, one.amount
            )
        };
        let mut items: Vec<usize> = claims.iter().map(|claim| claim.item).collect();
        items.sort_unstable();
        items.dedup();
        if items.len() == claims.len() || terms.limit.is_none() {
            let claims = out.claims.iter().map(stands).collect();
            assert_eq!(shown(claims), part[12], "{line}");
            assert_eq!(
                shown(out.uses.iter().map(uses).collect()),
                part[13],
                "{line}"
            );
        } else {
            // Which claim of an item the last interest below the limit goes to is a matter of how often one looks: together they are the same.
            let theirs = list(part[12], |one| {
                [n::<i64>(one[0]), n(one[1]), n(one[2]), n(one[3])]
            });
            for item in items {
                let mut both = [[0; 4]; 2];
                for (claim, (a, b)) in claims.iter().zip(out.claims.iter().zip(&theirs)) {
                    if claim.item == item {
                        for (at, one) in [a.amount, a.fee, a.late, a.charged].iter().enumerate() {
                            both[0][at] += one;
                            both[1][at] += b[at];
                        }
                    }
                }
                assert_eq!(both[0], both[1], "{line}");
            }
        }
        assert_eq!(
            shown(out.left.iter().map(i64::to_string).collect()),
            part[14],
            "{line}"
        );
    }
}

#[test]
fn stocks() {
    for line in include_str!("../files/stocks.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let unit = (part[1] != "-").then(|| Way::HalfUp.digits(n(part[1])));
        let method = match part[0] {
            "First" => StockMethod::First,
            "Last" => StockMethod::Last,
            "Moving" => StockMethod::Moving { unit },
            _ => StockMethod::Period { unit },
        };
        let layer = |one: &[&str]| Layer {
            quantity: d(one[0]),
            cost: n(one[1]),
        };
        let moves = list(part[4], |one| match one[0].strip_prefix('-') {
            Some(out) => Move::Out(d(out)),
            None => Move::In(layer(one)),
        });
        let made = stock(&list(part[3], layer), &moves, method, way(part[2]).to(1)).unwrap();
        let costs: Vec<i64> = made.rows.iter().map(|row| row.cost).collect();
        assert_eq!(costs, list(part[5], |one| n::<i64>(one[0])), "{line}");
        let last = made.rows.last().unwrap();
        assert_eq!(
            (last.quantity, last.value),
            (d(part[6]), n(part[7])),
            "{line}"
        );
        let left = made.left.iter().map(|layer| layer.cost).sum::<i64>();
        assert_eq!(left, last.value, "{line}");
    }
}

#[test]
fn assets() {
    let mut months = 0;
    for line in include_str!("../files/assets.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let life: u32 = n(part[4]);
        let (pace, more) = part[6].split_once(':').unwrap_or((part[6], ""));
        let method = match part[3] {
            "Straight" => Method::Straight { months: life },
            "Days" => Method::Days { months: life },
            "Digits" => Method::Digits {
                years: life / 12,
                rising: part[8] == "1",
            },
            _ => Method::Declining {
                months: life,
                factor: d(part[5]),
                pace: match pace {
                    "Year" => Pace::YearOfUse,
                    "Month" => Pace::Month,
                    _ => Pace::BusinessYear(n(more)),
                },
                then: match part[7] {
                    "Straight" => Then::Straight,
                    "Rest" => Then::Rest,
                    "Stays" => Then::Stays,
                    then => Then::Months(n(&then[7..])),
                },
            },
        };
        let (first, more) = part[9].split_once(':').unwrap_or((part[9], ""));
        let round = way(part[13]).to(1);
        let what = Asset {
            cost: n(part[0]),
            residual: n(part[1]),
            start: day(part[2]),
            method,
            first: match first {
                "Same" => First::Same,
                "Next" => First::Next,
                "UpTo" => First::UpTo(n(more)),
                "Days" => First::Days,
                "Half" => First::Half,
                "MiddleOfYear" => First::MiddleOfYear(n(more)),
                _ => First::MiddleOfQuarter(n(more)),
            },
            changes: list(part[10], |one| Change {
                month: day(one[0]),
                what: match one[1] {
                    "Life" => What::Life {
                        months: n(one[3]),
                        residual: n(one[4]),
                    },
                    "Value" => What::Value(n(one[2])),
                    _ => What::Added(n(one[2])),
                },
            }),
            sale: part[11].split_once(':').map(|(date, last)| Sale {
                date: day(date),
                price: 1000,
                last: match last {
                    "Whole" => Last::Whole,
                    "None" => Last::None,
                    "Days" => Last::Days,
                    _ => Last::Half,
                },
            }),
            carry: if part[12] == "1" {
                Carry::Exact(round)
            } else {
                Carry::Rounded(round)
            },
        };
        let made = depreciate(&what).unwrap_or_else(|error| panic!("{error}: {line}"));
        let row = |row: &AssetRow| {
            let month = row.month.strftime("%Y-%m");
            format!("{month}:{}:{}:{}", row.change, row.amount, row.book)
        };
        let seen: Vec<String> = made.rows.iter().map(row).collect();
        let wanted: Vec<&str> = part[14].split(';').filter(|one| *one != "-").collect();
        assert_eq!(seen, wanted, "{line}");
        for row in &made.rows {
            // The parts lead to the result, also where the residual value ends it.
            let lost = row.parts.iter().fold(d("0"), |all, part| all + part.lost);
            assert_eq!(lost, row.exact, "{line}");
        }
        if let Some(sold) = made.sold {
            let book = made.rows.last().map_or(what.cost, |row| row.book);
            assert_eq!((sold.book, sold.gain), (book, 1000 - book));
        }
        months += seen.len();
    }
    assert!(months > 5000, "{months}");
}

#[test]
fn leases() {
    let cost = |text: &str| match text.split_once('=') {
        Some((_, periods)) => Cost::Straight(n(periods)),
        None => Cost::Even,
    };
    let amounts = |text: &str| text.split(',').map(n).collect::<Vec<i64>>();
    for line in include_str!("../files/leases.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let start = day(part[0]);
        let extra = amounts(part[8]);
        let round = way(part[11]).to(1);
        let what = Lease {
            start,
            step: Step::Months {
                months: n(part[1]),
                day: start.day(),
            },
            payments: amounts(part[2]),
            advance: part[3] == "1",
            rate: d(part[4]),
            compound: match part[6] {
                "Nominal" => Compound::Nominal(n(part[7])),
                "Effective" => Compound::Effective(n(part[7])),
                _ => Compound::Days(DayCount::Act365),
            },
            prepaid: extra[0],
            costs: extra[1],
            restoring: extra[2],
            incentives: extra[3],
            cost: cost(part[5]),
            changes: if part[9] == "-" {
                vec![]
            } else {
                let one: Vec<&str> = part[9].split(':').collect();
                vec![LeaseChange {
                    period: n(one[0]),
                    new: (one[1] != "end").then(|| New {
                        cut: one[1].split_once('/').map(|(asset, liability)| Cut {
                            asset: d(asset),
                            liability: Kept::Share(d(liability)),
                        }),
                        payments: amounts(one[2]),
                        rate: d(one[3]),
                        cost: cost(one[4]),
                    }),
                    paid: n(one.last().unwrap()),
                }]
            },
            carry: if part[10] == "1" {
                Carry::Exact(round)
            } else {
                Carry::Rounded(round)
            },
        };
        let made = lease(&what).unwrap_or_else(|error| panic!("{error}: {line}"));
        assert_eq!(
            vec![made.first, made.liability, made.asset],
            amounts(part[12]),
            "{line}"
        );
        let altered: Vec<String> = made
            .altered
            .iter()
            .map(|one| {
                let Altered {
                    liability,
                    asset,
                    liability_cut,
                    asset_cut,
                    adjusted,
                    to_asset,
                    gain,
                    ..
                } = one;
                format!(
                    "{liability}:{asset}:{liability_cut}:{asset_cut}:{adjusted}:{to_asset}:{gain}"
                )
            })
            .collect();
        assert_eq!(altered, list(part[13], |one| one.join(":")), "{line}");
        let rows: Vec<String> = made
            .rows
            .iter()
            .map(|row| {
                let LeaseRow {
                    payment,
                    interest,
                    closing,
                    depreciation,
                    asset,
                    ..
                } = row;
                format!("{payment}:{interest}:{closing}:{depreciation}:{asset}")
            })
            .collect();
        assert_eq!(rows, part[14].split(';').collect::<Vec<_>>(), "{line}");
    }
}

#[test]
fn flats() {
    for line in include_str!("../files/flats.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        let months: u32 = n(part[6]);
        let mut what = crate::loan(n(part[1]), part[2], part[3], n(part[7]), part[8]);
        what.due = Due::Every {
            first: day(part[3]),
            step: Step::Months {
                months,
                day: n(part[4]),
            },
            count: n(part[7]),
        };
        what.interest = Interest::Flat {
            year: 12 / months,
            broken: match part[5] {
                "Whole" => Broken::Whole,
                "Share" => Broken::Share,
                _ => Broken::Days(DayCount::Act365),
            },
            spread: if part[9] == "Even" {
                Spread::Even
            } else {
                Spread::Digits
            },
        };
        what.kind = match part[0] {
            "Exact" => Kind::Equal(Instalment::Exact),
            "Principal" => Kind::EqualPrincipal,
            _ => Kind::InterestOnly,
        };
        what.balloon = n(part[10]);
        if part[11] != "-" {
            what.events = vec![Event {
                date: day(part[11]),
                amount: Extra::All,
                then: Adjust::Last,
            }];
        }
        (what.round_interest, what.round_instalment) = (way(part[12]).to(1), way(part[12]).to(1));
        let made = plan(&what).unwrap_or_else(|error| panic!("{error}: {line}"));
        let row = |row: &LoanRow| {
            let LoanRow {
                kind,
                date,
                interest,
                payment,
                principal,
                closing,
                ..
            } = row;
            format!("{kind:?}:{date}:{interest}:{payment}:{principal}:{closing}")
        };
        let seen: Vec<String> = made.rows.iter().map(row).collect();
        assert_eq!(seen, part[13].split(';').collect::<Vec<_>>(), "{line}");
    }
}

#[test]
fn small() {
    for line in include_str!("../files/small.txt").lines() {
        let part: Vec<&str> = line.split(' ').collect();
        if part[0] == "mirr" {
            let flows = list(part[1], |one| n(one[0]));
            let rate = mirr(&flows, d(part[2]), d(part[3]), Way::HalfEven.digits(15)).unwrap();
            let rate: f64 = n(&rate.to_string());
            let wanted: f64 = n(part[4]);
            assert!(
                (rate - wanted).abs() < 1e-12 * (1.0 + wanted.abs()),
                "{line}: {rate}"
            );
            continue;
        }
        let holidays: Vec<Date> = part[2].split(',').map(day).collect();
        let calendar =
            Calendar::new(&[Weekday::Saturday, Weekday::Sunday], &holidays, 252).unwrap();
        let roll = match part[1] {
            "Following" => Roll::Following,
            "ModifiedFollowing" => Roll::ModifiedFollowing,
            "Preceding" => Roll::Preceding,
            _ => Roll::ModifiedPreceding,
        };
        let moved = calendar.roll(day(part[3]), roll).unwrap();
        assert_eq!(moved, day(part[4]), "{line}");
        assert!(calendar.works(moved));
    }
}
