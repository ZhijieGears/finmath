//! How long things take: `cargo run --release --example speed`.

use std::hint::black_box;
use std::time::Instant;

use finmath::*;
use jiff::civil::date;

fn time<T>(name: &str, mut run: impl FnMut() -> Result<T, Error>) -> Result<(), Error> {
    let begin = Instant::now();
    let mut rounds = 0_u32;
    while begin.elapsed().as_millis() < 300 {
        black_box(run()?);
        rounds += 1;
    }
    // The best of five, each as long as a fifth of that.
    let rounds = (rounds / 5).max(1);
    let mut best = f64::MAX;
    for _ in 0..5 {
        let begin = Instant::now();
        for _ in 0..rounds {
            black_box(run()?);
        }
        best = best.min(begin.elapsed().as_secs_f64() / f64::from(rounds));
    }
    println!("{name:<58} {:>10.1} µs", best * 1e6);
    Ok(())
}

fn main() -> Result<(), Error> {
    let cent = Way::HalfUp.to(1);
    let start = date(2026, 1, 31);
    let loan = |count, interest| Loan {
        price: 250_000_00,
        down: 0,
        start,
        due: Due::Every {
            first: date(2026, 2, 28),
            step: Step::Months { months: 1, day: 31 },
            count,
        },
        rates: vec![Rate {
            from: start,
            rate: Decimal::from(45) / Decimal::from(1000),
        }],
        change: None,
        interest,
        kind: Kind::Equal(Instalment::Exact),
        balloon: 0,
        pauses: vec![],
        events: vec![],
        round_interest: cent,
        round_instalment: cent,
    };
    let months = Interest::Periods {
        year: 12,
        broken: Broken::Whole,
    };
    let mortgage = loan(360, months.clone());
    time("a loan of 360 months, equal instalments", || {
        plan(&mortgage)
    })?;
    let by_days = loan(360, Interest::Days(DayCount::ActActIsda));
    time("the same with ACT/ACT by days", || plan(&by_days))?;
    let extra = |month| Event {
        date: date(2026, month, 15),
        amount: Extra::Principal(1000_00),
        then: Adjust::Instalment,
    };
    let mut early = loan(360, months.clone());
    early.events = (3..=12).map(extra).collect();
    time("the same with ten early repayments", || plan(&early))?;
    let mut long = loan(
        100_000,
        Interest::Periods {
            year: 365,
            broken: Broken::Whole,
        },
    );
    long.due = Due::Every {
        first: date(2026, 2, 1),
        step: Step::Days(1),
        count: 100_000,
    };
    time("100,000 instalments, one each day", || plan(&long))?;

    let flows = plan(&mortgage)?.flows(start);
    let amounts: Vec<i64> = flows.iter().map(|flow| flow.amount).collect();
    let six = Way::HalfUp.digits(6);
    time("irr of its 361 payments", || irr(&amounts, six))?;
    time("xirr by ACT/365", || {
        xirr(&flows, &Time::Days(DayCount::Act365), six)
    })?;
    time("yearly cost by the EU directive", || {
        xirr(&flows, &Time::Eu(Unit::Months { months: 1, day: 31 }), six)
    })?;
    let mixed: Vec<i64> = (0..40)
        .map(|n| if n % 3 == 0 { -500_00 } else { 200_00 + n })
        .collect();
    time("irr of 40 payments with 26 changes of sign", || {
        irr(&mixed, six)
    })?;

    let machine = Asset {
        cost: 80_000_00,
        residual: 5_000_00,
        start: date(2026, 3, 10),
        method: Method::Declining {
            months: 120,
            factor: Decimal::from(2),
            pace: Pace::YearOfUse,
            then: Then::Straight,
        },
        first: First::Days,
        changes: vec![],
        sale: None,
        carry: Carry::Rounded(cent),
    };
    time("an asset over 120 months, double declining", || {
        depreciate(&machine)
    })?;
    let office = Lease {
        start: date(2026, 1, 1),
        step: Step::Months { months: 1, day: 1 },
        payments: vec![4_000_00; 120],
        advance: true,
        rate: Decimal::from(6) / Decimal::from(100),
        compound: Compound::Effective(12),
        prepaid: 0,
        costs: 0,
        restoring: 0,
        incentives: 0,
        cost: Cost::Straight(120),
        changes: vec![],
        carry: Carry::Rounded(cent),
    };
    time("a lease of 120 months", || lease(&office))?;

    let claims: Vec<Claim> = (1..=12)
        .map(|month| Claim {
            item: month as usize,
            due: date(2026, month, 5),
            part: Part::Principal,
            amount: 900_00,
            bears: true,
        })
        .collect();
    let paid: Vec<Paid> = (2..=12)
        .map(|month| Paid {
            date: date(2026, month, 20),
            amount: 850_00,
        })
        .collect();
    let terms = LateTerms {
        rates: LateRates::ByDays(vec![(0, Decimal::from(9) / Decimal::from(100))]),
        days: DayCount::Act365,
        grace: Grace::FromDue(3),
        compound: vec![],
        limit: None,
        fee: None,
        parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal],
        order: Order::Oldest,
        rounding: cent,
    };
    time("late payment: 12 claims, 11 payments", || {
        late(&claims, &paid, date(2027, 6, 1), &terms)
    })?;

    let moves: Vec<Move> = (0..100_000_i64)
        .map(|n| match n % 3 {
            0 => Move::In(Layer {
                quantity: Decimal::from(10 + n % 7),
                cost: 100_00 + n,
            }),
            _ => Move::Out(Decimal::from(4)),
        })
        .collect();
    time("100,000 moves of stock, first in first out", || {
        stock(&[], &moves, StockMethod::First, cent)
    })?;
    time("the same, moving average", || {
        stock(&[], &moves, StockMethod::Moving { unit: None }, cent)
    })?;

    // The slowest there are: at the limit of steps, or just below it.
    let swings = |count| -> Vec<i64> {
        let one = |n: i64| {
            if n % 2 == 0 {
                -1000 - n % 7
            } else {
                1003 + n % 5
            }
        };
        (0..count).map(one).collect()
    };
    time("slowest: irr of 1,000 payments that change sign", || {
        irr(&swings(1000), six)
    })?;
    let refused = |made: Result<Rates, Error>| match made {
        Err(Error::TooMany(_)) => Ok(()),
        _ => Err(Error::BadNumber),
    };
    time("slowest: the same with 100,000, refused", || {
        refused(irr(&swings(100_000), six))
    })?;
    long.events = (0..98)
        .map(|n| Event {
            date: date(2026, 2, 1).saturating_add(jiff::Span::new().days(3 * n)),
            amount: Extra::Principal(100),
            then: Adjust::Instalment,
        })
        .collect();
    time("slowest: 100,000 instalments, found anew 98 times", || {
        plan(&long)
    })?;
    let many = |count: i64| -> (Vec<Claim>, Vec<Paid>) {
        let day = |n: i64| date(2020, 1, 1).saturating_add(jiff::Span::new().days(n));
        let claim = |n: i64| Claim {
            item: n as usize / 2,
            due: day(n),
            part: Part::Principal,
            amount: 1000_00 + n,
            bears: true,
        };
        let payment = |n: i64| Paid {
            date: day(n + 30),
            amount: 990_00,
        };
        (
            (0..count).map(claim).collect(),
            (0..count).map(payment).collect(),
        )
    };
    let strict = LateTerms {
        days: DayCount::ActActIsda,
        limit: Some(Limit::Amount(100_00)),
        ..terms.clone()
    };
    for count in [1000, 3100] {
        let (claims, paid) = many(count);
        time(
            &format!("slowest: late with {count} claims, {count} payments"),
            || late(&claims, &paid, date(2040, 1, 1), &strict),
        )?;
    }
    let mut changing = office.clone();
    changing.step = Step::Days(1);
    changing.compound = Compound::Effective(365);
    changing.payments = vec![4_000_00; 90_000];
    let new = New {
        cut: None,
        payments: vec![3_000_00; 90_000],
        rate: Decimal::from(5) / Decimal::from(100),
        cost: Cost::Straight(90_000),
    };
    changing.changes = (2..110)
        .map(|period| LeaseChange {
            period,
            new: Some(new.clone()),
            paid: 0,
        })
        .collect();
    time("slowest: a lease of 90,000 days, changed 108 times", || {
        lease(&changing)
    })?;

    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let most = status.lines().find(|line| line.starts_with("VmHWM"));
        println!(
            "most memory of all this together: {}",
            most.unwrap_or_default().trim_start_matches("VmHWM:").trim()
        );
    }
    Ok(())
}
