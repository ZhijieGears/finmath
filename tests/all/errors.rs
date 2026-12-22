//! Every error, with the field it names.

use finmath::*;

use crate::{CENT, d, day, loan};

const NONE: Rounding = Way::HalfUp.to(0);

#[track_caller]
fn is<T: std::fmt::Debug>(made: Result<T, Error>, text: &str) {
    assert_eq!(made.unwrap_err().to_string(), text);
}

#[test]
fn numbers() {
    for text in [
        "",
        " 1",
        "1 ",
        "+",
        "-",
        ".",
        "1.",
        ".5",
        "1,5",
        "1e",
        "1e+",
        "1.2.3",
        "0x1",
        "NaN",
        "inf",
        "1_000",
        "１",
        "--1",
        "1e99999999999",
        "123456789012345678901234567890123456789",
    ] {
        is(text.parse::<Decimal>(), "bad_number");
    }
    assert_eq!("+1.50e2".parse::<Decimal>(), Ok(d("150")));
    assert_eq!(d("-0"), d("0"));
    is(d("9223372036854775807.5").money(CENT), "too_large");
    assert_eq!(d("9223372036854775807.4").money(CENT), Ok(i64::MAX));
    assert_eq!(d("-9223372036854775808").money(CENT), Ok(i64::MIN));
    is(d("1").money(NONE), "bad_input: rounding");
    is(d("1").round(Way::Up.digits(21)), "bad_input: digits");
    // Dividing by nought, and what is made of it, is no number and stays none.
    let none = d("1") / d("0");
    assert!(!none.good() && !(none * d("0")).good() && !(none - none).good());
    assert_eq!(none.to_string(), "?");
    // It is not more, less or equal to anything, itself included, as with floats.
    for other in [none, d("0"), d("1"), d("-1")] {
        assert_eq!(none.partial_cmp(&other), None);
        assert!(none != other && other != none);
        let any = [none > other, none < other, none >= other, none <= other];
        assert_eq!(any, [false; 4]);
    }
    is(none.money(CENT), "too_large");
    is(none.round(Way::Up.digits(2)), "too_large");
    let mut power = d("1e10");
    for _ in 0..40 {
        power = power * power;
    }
    assert!(!power.good());
}

#[test]
fn days() {
    let step = |step| dates(day("2026-01-31"), step, 3);
    is(step(Step::Days(0)), "bad_input: step");
    is(step(Step::Months { months: 0, day: 31 }), "bad_input: step");
    is(step(Step::Months { months: 1, day: 0 }), "bad_input: step");
    is(step(Step::Months { months: 1, day: 32 }), "bad_input: step");
    is(
        step(Step::Months { months: 1, day: 30 }),
        "bad_input: first",
    );
    is(
        dates(day("2026-01-01"), Step::Days(1), MAX + 1),
        "too_many: dates",
    );
    is(dates(day("9999-01-01"), Step::Days(300), 3), "too_large");
    is(
        count(day("2026-02-01"), day("2026-01-01"), &DayCount::Act360),
        "bad_input: to",
    );
    let week =
        [1, 2, 3, 4, 5, 6, 7].map(|n| jiff::civil::Weekday::from_monday_one_offset(n).unwrap());
    is(Calendar::new(&week, &[], 252), "bad_input: rest");
    is(Calendar::new(&[], &[], 0), "bad_input: year");
    is(
        Calendar::new(&[], &vec![day("2026-01-01"); MAX + 1], 1),
        "too_many: holidays",
    );
    let closed = Calendar::new(&[], &[day("9999-12-31")], 1).unwrap();
    is(closed.roll(day("9999-12-31"), Roll::Following), "too_large");
}

#[test]
fn interest() {
    let (from, to) = (day("2026-01-01"), day("2026-07-01"));
    let base = [Balance { from, amount: 100 }];
    let rate = |date: &str| Rate {
        from: day(date),
        rate: d("0.1"),
    };
    let rates = [rate("2026-01-01")];
    let how = &DayCount::Act365;
    let all = Each::Total(CENT);
    is(
        accrue(to, from, &base, &rates, how, &[], all),
        "bad_input: to",
    );
    is(
        accrue(from, to, &[], &rates, how, &[], all),
        "bad_input: balances",
    );
    is(
        accrue(from, to, &base, &[], how, &[], all),
        "bad_input: rates",
    );
    is(
        accrue(from, to, &base, &[rate("2026-01-02")], how, &[], all),
        "bad_entry: rates 0",
    );
    is(
        accrue(from, to, &base, &[rates[0], rates[0]], how, &[], all),
        "bad_entry: rates 1",
    );
    is(
        accrue(from, to, &base, &rates, how, &[from], all),
        "bad_entry: compound 0",
    );
    is(
        accrue(from, to, &base, &rates, how, &[day("2027-01-01")], all),
        "bad_entry: compound 0",
    );
    is(
        accrue(from, to, &base, &rates, how, &[], Each::Total(NONE)),
        "bad_input: each",
    );
    is(
        accrue(
            from,
            to,
            &base,
            &rates,
            how,
            &[],
            Each::Day(Way::Up.digits(99), CENT),
        ),
        "bad_input: each",
    );
    is(
        accrue(from, to, &[base[0]; MAX + 1], &rates, how, &[], all),
        "too_many: balances",
    );
    let huge = [Balance {
        from,
        amount: i64::MAX,
    }];
    let much = [Rate { from, rate: d("9") }];
    is(accrue(from, to, &huge, &much, how, &[], all), "too_large");

    let six = Way::HalfUp.digits(6);
    let year = Quote::Effective;
    is(
        convert(d("0.1"), Quote::Nominal(0), year, six),
        "bad_input: from",
    );
    is(
        convert(d("0.1"), year, Quote::Periodic(0), six),
        "bad_input: to",
    );
    is(
        convert(d("0.1"), Quote::Simple(d("0")), year, six),
        "bad_input: from",
    );
    is(
        convert(d("0.1"), year, Quote::Discount(d("-1")), six),
        "bad_input: to",
    );
    is(
        convert(d("-1"), year, Quote::Continuous, six),
        "bad_input: rate",
    );
    is(
        convert(d("2"), Quote::Discount(d("0.5")), year, six),
        "bad_input: rate",
    );
    is(
        convert(d("0.1"), year, year, Way::Up.digits(21)),
        "bad_input: digits",
    );
    is(
        convert(d("1e30"), Quote::Continuous, year, six),
        "too_large",
    );
}

#[test]
fn values_over_time() {
    let six = Way::HalfUp.digits(6);
    is(irr(&[100, 200], six).unwrap().only(), "no_rate");
    is(irr(&[], six).unwrap().only(), "no_rate");
    is(irr(&[0, 0], six).unwrap().only(), "no_rate");
    is(
        irr(&[-100, 230, -132], six).unwrap().only(),
        "several_rates",
    );
    is(irr(&vec![1; MAX + 1], six), "too_many: amounts");
    is(irr(&[-1, 2], Way::Up.digits(21)), "bad_input: digits");
    is(npv(&[1], d("-1"), CENT), "bad_input: rate");
    is(npv(&[1], d("0.1"), NONE), "bad_input: rounding");
    is(npv(&[0, i64::MAX, i64::MAX], d("-0.5"), CENT), "too_large");
    let time = Time::Days(DayCount::Act365);
    is(xirr(&[], &time, six), "bad_input: flows");
    is(xnpv(&[], &time, d("0.1"), CENT), "bad_input: flows");
    let flow = [Flow {
        date: day("2026-01-01"),
        amount: 1,
    }];
    is(
        xirr(&flow, &Time::Eu(Unit::Months { months: 0, day: 31 }), six),
        "bad_input: time",
    );
    is(
        xirr(&flow, &Time::Us(Unit::Weeks(0)), six),
        "bad_input: time",
    );
    is(xirr(&vec![flow[0]; MAX + 1], &time, six), "too_many: flows");
    is(mirr(&[1, 2], d("0"), d("0"), six), "no_rate");
    is(mirr(&[-1, -2], d("0"), d("0"), six), "no_rate");
    is(mirr(&[-1, 2], d("-1"), d("0"), six), "bad_input: borrowed");
    is(mirr(&[-1, 2], d("0"), d("-2"), six), "bad_input: put_away");

    let one = Annuity {
        rate: d("0.01"),
        count: d("12"),
        payment: -5,
        present: 1000,
        future: 0,
        first: false,
    };
    is(one.count(six), "bad_input: payment"); // not even the interest
    is(
        Annuity {
            rate: d("-1"),
            ..one
        }
        .count(six),
        "bad_input: rate",
    );
    is(
        Annuity {
            rate: d("-1"),
            ..one
        }
        .future(CENT),
        "bad_input: rate",
    );
    is(
        Annuity {
            rate: d("0"),
            payment: 0,
            ..one
        }
        .count(six),
        "bad_input: payment",
    );
    is(
        Annuity {
            count: d("0"),
            ..one
        }
        .payment(CENT),
        "bad_input: count",
    );
    is(
        Annuity {
            count: d("1.5"),
            ..one
        }
        .rate(six),
        "bad_input: count",
    );
    is(
        Annuity {
            count: d("100000"),
            ..one
        }
        .rate(six),
        "too_many: count",
    );
    is(one.present(NONE), "bad_input: rounding");
    is(
        Annuity {
            rate: d("9"),
            count: d("99999"),
            ..one
        }
        .future(CENT),
        "too_large",
    );
}

#[test]
fn loans() {
    let good = loan(1000_00, "2026-01-01", "2026-02-01", 12, "0.12");
    assert!(plan(&good).is_ok());
    let but = |change: &dyn Fn(&mut Loan)| {
        let mut one = good.clone();
        change(&mut one);
        plan(&one)
    };
    let second = Rate {
        from: day("2026-06-01"),
        rate: d("0.1"),
    };
    let event = |date, amount, then| Event {
        date: day(date),
        amount,
        then,
    };
    let pause = |first, last| Pause {
        first,
        last,
        interest: Paused::Paid,
    };
    is(but(&|l| l.price = 0), "bad_input: price");
    is(but(&|l| l.down = -1), "bad_input: down");
    is(but(&|l| l.down = 1000_00), "bad_input: down");
    is(but(&|l| l.due = Due::On(vec![])), "bad_input: due");
    is(but(&|l| l.due = Due::On(vec![l.start])), "bad_entry: due 0");
    is(but(&|l| l.rates.clear()), "bad_input: rates");
    is(but(&|l| l.rates[0].rate = d("-0.1")), "bad_entry: rates 0");
    is(but(&|l| l.rates.push(second)), "bad_input: change");
    is(
        but(&|l| {
            l.interest = Interest::Periods {
                year: 0,
                broken: Broken::Whole,
            }
        }),
        "bad_input: interest",
    );
    is(but(&|l| l.balloon = -1), "bad_input: balloon");
    is(but(&|l| l.balloon = 1000_00), "bad_input: balloon");
    is(
        but(&|l| (l.balloon, l.kind) = (1, Kind::InterestOnly)),
        "bad_input: balloon",
    );
    is(
        but(&|l| l.round_interest = NONE),
        "bad_input: round_interest",
    );
    is(
        but(&|l| l.round_instalment = NONE),
        "bad_input: round_instalment",
    );
    is(
        but(&|l| l.kind = Kind::Equal(Instalment::Given(0))),
        "bad_input: kind",
    );
    is(
        but(&|l| l.kind = Kind::Equal(Instalment::Standard { year: 0 })),
        "bad_input: kind",
    );
    is(but(&|l| l.kind = Kind::Own(vec![])), "bad_input: kind");
    is(
        but(&|l| l.kind = Kind::Own(vec![Own::Rest; 12])),
        "bad_entry: kind 0",
    );
    is(
        but(&|l| l.kind = Kind::Own(vec![Own::Principal(1); 12])),
        "bad_entry: kind 11",
    );
    is(
        but(&|l| {
            let mut own = vec![Own::Principal(900_00); 11];
            own.push(Own::Rest);
            l.kind = Kind::Own(own);
        }),
        "bad_entry: kind 1",
    );
    is(
        but(&|l| l.pauses = vec![pause(0, 1)]),
        "bad_entry: pauses 0",
    );
    is(
        but(&|l| l.pauses = vec![pause(1, 2), pause(2, 3)]),
        "bad_entry: pauses 1",
    );
    is(
        but(&|l| l.pauses = vec![pause(3, 12)]),
        "bad_entry: pauses 0",
    ); // the last one has to be paid
    is(
        but(&|l| (l.pauses, l.kind) = (vec![pause(1, 1)], Kind::AtEnd { compound: true })),
        "bad_input: pauses",
    );
    let last = Adjust::Last;
    is(
        but(&|l| l.events = vec![event("2025-01-01", Extra::All, last)]),
        "bad_entry: events 0",
    );
    is(
        but(&|l| l.events = vec![event("2026-03-10", Extra::Principal(0), last)]),
        "bad_entry: events 0",
    );
    is(
        but(&|l| l.events = vec![event("2026-03-10", Extra::Lent(-5), last)]),
        "bad_entry: events 0",
    );
    is(
        but(&|l| l.events = vec![event("2026-03-10", Extra::Principal(2000_00), last)]),
        "bad_entry: events 0",
    );
    is(
        but(&|l| l.events = vec![event("2026-03-10", Extra::Payment(1), last)]),
        "bad_entry: events 0",
    ); // not even the interest
    is(
        but(&|l| l.events = vec![event("2027-03-10", Extra::All, last)]),
        "bad_entry: events 0",
    ); // after the end
    is(
        but(&|l| {
            l.events = vec![
                event("2026-03-10", Extra::Principal(5), last),
                event("2026-03-01", Extra::All, last),
            ]
        }),
        "bad_entry: events 1",
    );
    // An instalment that was given is not found anew.
    let given = Kind::Equal(Instalment::Given(100_00));
    is(
        but(&|l| {
            l.kind = given.clone();
            l.events = vec![event("2026-03-10", Extra::Principal(5), Adjust::Instalment)];
        }),
        "bad_entry: events 0",
    );
    is(
        but(&|l| {
            l.kind = given.clone();
            l.rates.push(second);
            l.change = Some(RateChange {
                when: When::Day,
                then: Adjust::Instalment,
            });
        }),
        "bad_input: change",
    );
    // Less than the interest: it would never end.
    is(
        but(&|l| l.kind = Kind::Equal(Instalment::Given(5_00))),
        "not_repaid: 1",
    );
    is(
        but(&|l| {
            l.kind = Kind::Equal(Instalment::Given(10_00));
            l.events = vec![event("2026-03-10", Extra::Lent(100_00), Adjust::Term)];
        }),
        "not_repaid: 3",
    );
    // Later, but there are no more dates.
    is(
        but(&|l| {
            l.due = Due::On(vec![
                day("2026-02-01"),
                day("2026-03-01"),
                day("2026-04-01"),
            ]);
            l.events = vec![event("2026-02-10", Extra::Lent(1000_00), Adjust::Term)];
        }),
        "not_repaid: 3",
    );
    is(
        but(&|l| {
            l.due = Due::Every {
                first: day("2026-02-01"),
                step: Step::Days(1),
                count: MAX + 1,
            }
        }),
        "too_many: dates",
    );
    is(
        but(&|l| l.events = vec![event("2026-03-10", Extra::Principal(1), last); MAX + 1]),
        "too_many: events",
    );
    is(but(&|l| l.price = i64::MAX), "too_large");

    let flat = |spread| Interest::Flat {
        year: 12,
        broken: Broken::Whole,
        spread,
    };
    is(
        but(&|l| {
            l.interest = Interest::Flat {
                year: 0,
                broken: Broken::Whole,
                spread: Spread::Even,
            }
        }),
        "bad_input: interest",
    );
    is(
        but(&|l| (l.interest, l.pauses) = (flat(Spread::Even), vec![pause(1, 1)])),
        "bad_input: interest",
    );
    is(
        but(&|l| (l.interest, l.kind) = (flat(Spread::Even), Kind::AtEnd { compound: false })),
        "bad_input: interest",
    );
    is(
        but(&|l| {
            (l.interest, l.events) = (
                flat(Spread::Even),
                vec![event("2026-03-10", Extra::Lent(1), last)],
            )
        }),
        "bad_input: interest",
    );
}

// Interest for the 12th part of a year on payments that are a year apart, or 90 days, is refused: it would be wrong by as much, in silence.
#[test]
fn steps_that_are_not_those_of_the_rate() {
    let good = loan(1000_00, "2026-01-01", "2026-02-01", 12, "0.12");
    let with = |change: &dyn Fn(&mut Loan)| {
        let mut one = good.clone();
        change(&mut one);
        plan(&one).map(|plan| plan.rows.len())
    };
    let every = |first: &str, step| Due::Every {
        first: day(first),
        step,
        count: 3,
    };
    let periods = |year| Interest::Periods {
        year,
        broken: Broken::Whole,
    };
    let month = |months| Step::Months { months, day: 1 };
    let yearly = every("2027-01-01", month(12));
    is(with(&|l| l.due = yearly.clone()), "bad_input: interest");
    is(with(&|l| l.interest = periods(1)), "bad_input: interest");
    is(
        with(&|l| {
            l.interest = Interest::Flat {
                year: 4,
                broken: Broken::Whole,
                spread: Spread::Even,
            }
        }),
        "bad_input: interest",
    );
    is(
        with(&|l| l.kind = Kind::Equal(Instalment::Standard { year: 4 })),
        "bad_input: kind",
    );
    for (step, year) in [
        (month(12), 1),
        (month(3), 4),
        (Step::Days(7), 52),
        (Step::Days(30), 12),
        (Step::Days(14), 26),
        (Step::Days(360), 1),
    ] {
        let due = every("2026-02-01", step);
        let made = with(&|l| (l.due, l.interest) = (due.clone(), periods(year)));
        assert_eq!(made, Ok(3), "{step:?}");
        let made = with(&|l| (l.due, l.interest) = (due.clone(), periods(year + 1)));
        is(made, "bad_input: interest");
    }

    // Days that were agreed one by one may be moved a little, by a Sunday or a holiday.
    let on = |days: &[&str]| Due::On(days.iter().map(|one| day(one)).collect());
    let moved = on(&["2026-02-02", "2026-02-28", "2026-04-01"]);
    assert_eq!(with(&|l| l.due = moved.clone()), Ok(3));
    let missing = on(&["2026-02-02", "2026-03-02", "2026-05-01"]);
    is(with(&|l| l.due = missing.clone()), "bad_entry: due 2");
    // How long a whole period is cannot be told from them.
    is(
        with(&|l| {
            l.due = moved.clone();
            l.interest = Interest::Periods {
                year: 12,
                broken: Broken::Share,
            };
        }),
        "bad_input: interest",
    );
}

#[test]
fn late_payments() {
    let claim = Claim {
        item: 0,
        due: day("2026-01-01"),
        part: Part::Principal,
        amount: 100,
        bears: true,
    };
    let good = LateTerms {
        rates: LateRates::ByDays(vec![(0, d("0.1"))]),
        days: DayCount::Act365,
        grace: Grace::FromDue(0),
        compound: vec![],
        limit: None,
        fee: None,
        parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal],
        order: Order::Oldest,
        rounding: CENT,
    };
    let until = day("2026-06-01");
    let paid = |date, amount| Paid {
        date: day(date),
        amount,
    };
    let run = |claims: &[Claim], paid: &[Paid]| late(claims, paid, until, &good);
    is(
        run(&[Claim { amount: 0, ..claim }], &[]),
        "bad_entry: claims 0",
    );
    is(
        run(
            &[
                claim,
                Claim {
                    part: Part::Late,
                    ..claim
                },
            ],
            &[],
        ),
        "bad_entry: claims 1",
    );
    is(run(&[claim], &[paid("2026-02-01", 0)]), "bad_entry: paid 0");
    is(run(&[claim], &[paid("2026-06-02", 1)]), "bad_entry: paid 0");
    is(
        run(&[claim], &[paid("2026-02-02", 1), paid("2026-02-01", 1)]),
        "bad_entry: paid 1",
    );
    is(run(&vec![claim; MAX + 1], &[]), "too_many: claims");
    is(
        run(&vec![claim; 10_000], &vec![paid("2026-02-02", 1); 10_000]),
        "too_many: steps",
    );
    let but = |change: &dyn Fn(&mut LateTerms)| {
        let mut one = good.clone();
        change(&mut one);
        late(&[claim], &[], until, &one)
    };
    is(
        but(&|t| t.rates = LateRates::ByDays(vec![])),
        "bad_input: rates",
    );
    is(
        but(&|t| t.rates = LateRates::ByDate(vec![])),
        "bad_input: rates",
    );
    is(
        but(&|t| t.rates = LateRates::ByDays(vec![(1, d("0.1"))])),
        "bad_entry: rates 0",
    );
    is(
        but(&|t| t.rates = LateRates::ByDays(vec![(0, d("0.1")), (0, d("0.1"))])),
        "bad_entry: rates 1",
    );
    is(
        but(&|t| {
            t.rates = LateRates::ByDate(vec![Rate {
                from: day("2026-01-02"),
                rate: d("0.1"),
            }])
        }),
        "bad_entry: rates 0",
    );
    is(but(&|t| t.fee = Some(Fee::Amount(-1))), "bad_input: fee");
    is(
        but(&|t| t.fee = Some(Fee::More(1, d("-1")))),
        "bad_input: fee",
    );
    is(
        but(&|t| t.limit = Some(Limit::Amount(-1))),
        "bad_input: limit",
    );
    is(
        but(&|t| t.limit = Some(Limit::Share(d("-1")))),
        "bad_input: limit",
    );
    is(but(&|t| t.parts[0] = Part::Principal), "bad_input: parts");
    is(
        but(&|t| t.compound = vec![until, until]),
        "bad_entry: compound 1",
    );
    is(but(&|t| t.rounding = NONE), "bad_input: rounding");
}

#[test]
fn assets() {
    let good = Asset {
        cost: 1000,
        residual: 100,
        start: day("2026-01-15"),
        method: Method::Straight { months: 12 },
        first: First::Same,
        changes: vec![],
        sale: None,
        carry: Carry::Rounded(CENT),
    };
    let but = |change: &dyn Fn(&mut Asset)| {
        let mut one = good.clone();
        change(&mut one);
        depreciate(&one)
    };
    let change = |month, what| Change {
        month: day(month),
        what,
    };
    let used = |used: &[&str]| Method::Use {
        total: d("100"),
        used: used.iter().map(|one| d(one)).collect(),
    };
    let sale = |date, price| {
        Some(Sale {
            date: day(date),
            price,
            last: Last::Days,
        })
    };
    let falls = |factor, pace| Method::Declining {
        months: 12,
        factor: d(factor),
        pace,
        then: Then::Straight,
    };
    is(but(&|a| a.cost = 0), "bad_input: cost");
    is(but(&|a| a.residual = 1001), "bad_input: residual");
    is(but(&|a| a.residual = -1), "bad_input: residual");
    is(but(&|a| a.carry = Carry::Exact(NONE)), "bad_input: carry");
    is(but(&|a| a.first = First::UpTo(32)), "bad_input: first");
    is(
        but(&|a| a.first = First::MiddleOfYear(13)),
        "bad_input: first",
    );
    is(
        but(&|a| (a.first, a.method) = (First::Half, Method::Days { months: 12 })),
        "bad_input: first",
    );
    is(
        but(&|a| a.method = Method::Straight { months: 0 }),
        "bad_input: method",
    );
    is(
        but(&|a| a.method = falls("0", Pace::Month)),
        "bad_input: method",
    );
    is(
        but(&|a| a.method = falls("13", Pace::Month)),
        "bad_input: method",
    );
    is(
        but(&|a| a.method = falls("2", Pace::BusinessYear(0))),
        "bad_input: method",
    );
    is(
        but(&|a| a.method = Method::Straight { months: 100_001 }),
        "too_many: months",
    );
    is(
        but(&|a| {
            a.method = Method::Digits {
                years: u32::MAX,
                rising: false,
            }
        }),
        "too_many: months",
    );
    is(
        but(&|a| a.method = used(&["10", "-1"])),
        "bad_entry: used 1",
    );
    is(
        but(&|a| (a.method, a.sale) = (used(&["10"]), sale("2026-03-10", 0))),
        "bad_entry: used 1",
    );
    is(but(&|a| a.sale = sale("2026-01-14", 0)), "bad_input: sale");
    is(but(&|a| a.sale = sale("2026-01-20", -1)), "bad_input: sale");
    is(
        but(&|a| a.changes = vec![change("2026-01-01", What::Value(5))]),
        "bad_entry: changes 0",
    );
    is(
        but(&|a| a.changes = vec![change("2026-03-01", What::Value(-5))]),
        "bad_entry: changes 0",
    );
    is(
        but(&|a| a.changes = vec![change("2027-03-01", What::Value(5))]),
        "bad_entry: changes 0",
    ); // its life is over
    is(
        but(&|a| {
            a.changes = vec![
                change("2026-05-01", What::Added(5)),
                change("2026-04-01", What::Added(5)),
            ]
        }),
        "bad_entry: changes 1",
    );
    is(
        but(&|a| {
            a.changes = vec![change(
                "2026-03-01",
                What::Total {
                    total: d("5"),
                    residual: 0,
                },
            )]
        }),
        "bad_entry: changes 0",
    );
    is(
        but(&|a| {
            a.changes = vec![change(
                "2026-03-01",
                What::Life {
                    months: 0,
                    residual: 0,
                },
            )]
        }),
        "bad_entry: changes 0",
    );
    is(but(&|a| a.start = day("9999-06-01")), "too_large");
    is(years(&[], 0), "bad_input: first");
}

#[test]
fn leases() {
    let good = Lease {
        start: day("2026-01-01"),
        step: Step::Months { months: 1, day: 1 },
        payments: vec![100; 12],
        advance: true,
        rate: d("0.05"),
        compound: Compound::Nominal(12),
        prepaid: 0,
        costs: 0,
        restoring: 0,
        incentives: 0,
        cost: Cost::Straight(12),
        changes: vec![],
        carry: Carry::Rounded(CENT),
    };
    let but = |change: &dyn Fn(&mut Lease)| {
        let mut one = good.clone();
        change(&mut one);
        lease(&one)
    };
    let new = New {
        cut: None,
        payments: vec![100; 5],
        rate: d("0.05"),
        cost: Cost::Even,
    };
    let change = |period, new| LeaseChange {
        period,
        new,
        paid: 0,
    };
    let cut = |asset, share| {
        Some(New {
            cut: Some(Cut {
                asset: d(asset),
                liability: Kept::Share(d(share)),
            }),
            ..new.clone()
        })
    };
    is(but(&|l| l.payments.clear()), "bad_input: payments");
    is(but(&|l| l.payments[3] = -1), "bad_input: payments");
    is(but(&|l| l.cost = Cost::Straight(0)), "bad_input: payments");
    is(
        but(&|l| l.compound = Compound::Effective(0)),
        "bad_input: compound",
    );
    is(but(&|l| l.rate = d("-12")), "bad_input: rate");
    is(but(&|l| l.prepaid = -1), "bad_input: prepaid");
    is(but(&|l| l.costs = -1), "bad_input: costs");
    is(but(&|l| l.restoring = -1), "bad_input: restoring");
    is(but(&|l| l.incentives = -1), "bad_input: incentives");
    is(but(&|l| l.incentives = 9999), "bad_input: incentives");
    is(but(&|l| l.step = Step::Days(0)), "bad_input: step");
    // A rate for months with payments each year, and the other way round.
    let step = |months| Step::Months { months, day: 1 };
    is(but(&|l| l.step = step(12)), "bad_input: compound");
    is(
        but(&|l| l.compound = Compound::Nominal(1)),
        "bad_input: compound",
    );
    is(but(&|l| l.step = Step::Days(7)), "bad_input: compound");
    is(
        but(&|l| l.changes = vec![change(1, None)]),
        "bad_entry: changes 0",
    );
    is(
        but(&|l| l.changes = vec![change(14, None)]),
        "bad_entry: changes 0",
    );
    is(
        but(&|l| l.changes = vec![change(3, None), change(4, None)]),
        "bad_entry: changes 1",
    );
    is(
        but(&|l| l.changes = vec![change(3, cut("1.1", "1"))]),
        "bad_entry: changes 0",
    );
    is(
        but(&|l| l.changes = vec![change(3, cut("1", "-0.1"))]),
        "bad_entry: changes 0",
    );
    is(but(&|l| l.payments = vec![1; MAX + 1]), "too_many: periods");

    let flows = vec![Flow {
        date: day("2027-01-01"),
        amount: 110,
    }];
    let good = Amortise {
        start: day("2026-01-01"),
        amount: 100,
        flows,
        rate: None,
        compound: Compound::Effective(1),
        carry: Carry::Rounded(CENT),
    };
    let but = |change: &dyn Fn(&mut Amortise)| {
        let mut one = good.clone();
        change(&mut one);
        amortise(&one)
    };
    is(but(&|a| a.amount = 0), "bad_input: amount");
    is(but(&|a| a.flows.clear()), "bad_input: flows");
    is(but(&|a| a.flows[0].date = a.start), "bad_entry: flows 0");
    is(but(&|a| a.flows[0].amount = -1), "no_rate");
    is(but(&|a| a.rate = Some(d("-1"))), "bad_input: rate");
    // A period of a year that is a month, or three years.
    is(
        but(&|a| a.flows[0].date = day("2026-02-01")),
        "bad_entry: flows 0",
    );
    is(
        but(&|a| a.flows[0].date = day("2029-01-01")),
        "bad_entry: flows 0",
    );
    // Of 100 at 5 % with 110 coming back 5 are too many; found, the rate leaves nothing.
    assert_eq!(but(&|a| a.rate = Some(d("0.05"))).unwrap().left, -5);
    assert_eq!(good.rate, None);
    assert_eq!(amortise(&good).unwrap().left, 0);
}

#[test]
fn stocks() {
    let layer = |quantity, cost| Layer {
        quantity: d(quantity),
        cost,
    };
    let run = |opening: &[Layer], moves: &[Move], method| stock(opening, moves, method, CENT);
    let ten = [layer("10", 100)];
    for method in [
        StockMethod::First,
        StockMethod::Last,
        StockMethod::Moving { unit: None },
        StockMethod::Period { unit: None },
    ] {
        is(run(&[layer("0", 1)], &[], method), "bad_entry: opening 0");
        is(
            run(&ten, &[Move::In(layer("1", -1))], method),
            "bad_entry: moves 0",
        );
        is(
            run(&ten, &[Move::In(layer("0", 0))], method),
            "bad_entry: moves 0",
        );
        // Nothing sold, as happens in a list made by a program, costs nothing.
        let none = run(&ten, &[Move::Out(d("0"))], method).unwrap();
        assert_eq!((none.rows[0].cost, none.rows[0].value), (0, 100));
        is(
            run(
                &ten,
                &[Move::Out(d("5")), Move::Out(d("5.001")), Move::In(ten[0])],
                method,
            ),
            "not_enough: 1",
        );
        is(
            run(&vec![ten[0]; MAX + 1], &[], method),
            "too_many: opening",
        );
        is(
            run(&[layer("1", i64::MAX), layer("1", 1)], &[], method),
            "too_large",
        );
    }
    is(
        run(
            &ten,
            &[],
            StockMethod::Moving {
                unit: Some(Way::Up.digits(30)),
            },
        ),
        "bad_input: unit",
    );
    is(
        stock(&ten, &[], StockMethod::First, NONE),
        "bad_input: rounding",
    );
}

#[test]
fn codes() {
    let all = [
        (Error::BadNumber, "bad_number"),
        (Error::BadInput("x"), "bad_input"),
        (Error::BadEntry("x", 0), "bad_entry"),
        (Error::TooMany("x"), "too_many"),
        (Error::TooLarge, "too_large"),
        (Error::NotRepaid(1), "not_repaid"),
        (Error::NoRate, "no_rate"),
        (Error::SeveralRates, "several_rates"),
        (Error::NotEnough(0), "not_enough"),
    ];
    for (error, code) in all {
        assert_eq!(error.code(), code);
    }
}
