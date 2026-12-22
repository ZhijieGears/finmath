//! The yearly cost of a credit, against the texts that prescribe it.

use finmath::*;
use jiff::civil::Date;

use crate::{CENT, d, day};

fn flow(date: Date, amount: i64) -> Flow {
    Flow { date, amount }
}

/// The time from one day to another: whole periods or years, and the part with simple interest.
#[track_caller]
fn time(from: &str, to: &str, time: Time) -> (Span, Span) {
    let flows = [flow(day(from), -100), flow(day(to), 100)];
    let made = xnpv(&flows, &time, d("0.05"), CENT).unwrap();
    (made.steps[1].time, made.steps[1].simple)
}

/// Whether a span is the sum of so many whole units, each a part of a year, and of so many days.
#[track_caller]
fn is(span: Span, whole: (i64, i64), days: (i64, i64)) {
    let wanted = (whole.0 * days.1 + days.0 * whole.1, whole.1 * days.1);
    assert_eq!(
        span.over * wanted.1,
        span.under * wanted.0,
        "{span:?} is not {whole:?} + {days:?}"
    );
}

const fn months(day: i8) -> Unit {
    Unit::Months { months: 1, day }
}

// Directive 98/7/EC, annex III: the equation is that of the directives in force. Part A counts days, part B equal months.
#[test]
fn yearly_cost_of_the_eu() {
    let flow = |date, amount| flow(day(date), amount);
    let two = Way::HalfUp.digits(4);
    let rate =
        |flows: &[Flow], time: &Time| xirr(flows, time, two).unwrap().only().unwrap().to_string();
    let (years, months) = (
        Time::Eu(Unit::Years { day: 31 }),
        Time::Eu(Unit::Months { months: 1, day: 31 }),
    );

    let one = [flow("1994-01-01", -1000_00), flow("1995-07-01", 1200_00)];
    assert_eq!(
        (rate(&one, &years), rate(&one, &months)),
        ("0.1296".into(), "0.1292".into())
    );
    let two = [flow("1994-01-01", -950_00), flow("1995-07-01", 1200_00)];
    assert_eq!(rate(&two, &months), "0.1685");
    let three = [
        flow("1994-01-01", -1000_00),
        flow("1995-01-01", 600_00),
        flow("1996-01-01", 600_00),
    ];
    assert_eq!(
        (rate(&three, &years), rate(&three, &months)),
        ("0.1307".into(), "0.1307".into())
    );
}

// Guidelines of the Commission on Directive 2008/48/EC, SWD(2012) 128, 4.1.1: the examples there.
#[test]
fn time_in_the_guidelines_of_the_commission() {
    for (from, to, whole, days) in [
        ("2013-02-25", "2013-03-28", 1, (3, 366)),
        ("2013-02-26", "2013-03-29", 1, (2, 366)),
        ("2012-02-26", "2012-03-29", 1, (3, 366)),
        ("2012-01-12", "2012-03-15", 2, (3, 365)),
        ("2013-01-12", "2013-02-15", 1, (3, 366)),
        ("2012-12-01", "2013-02-02", 2, (1, 366)),
    ] {
        // None of them is on the last day of a month, so it does not matter which day is agreed.
        for agreed in [1, 28, 30, 31] {
            let (span, _) = time(from, to, Time::Eu(months(agreed)));
            is(span, (whole, 12), days);
        }
    }
    for (to, whole) in [("2012-02-15", 0), ("2013-02-15", 1), ("2014-02-15", 2)] {
        let (span, _) = time("2012-01-12", to, Time::Eu(Unit::Years { day: 15 }));
        is(span, (whole, 1), (34, 365));
    }
}

// The same guidelines: "any reference to a day which does exist is a reference to that date". So the 28th of February goes back to the 28th of January if payments are on the 28th, and to the 31st only if they are on the last of each month.
#[test]
fn the_last_of_a_short_month_in_the_eu() {
    let eu = |from, to, day| time(from, to, Time::Eu(months(day))).0;
    is(eu("2013-01-25", "2013-02-28", 28), (1, 12), (3, 366));
    is(eu("2013-01-25", "2013-02-28", 31), (1, 12), (6, 366));
    is(eu("2013-01-12", "2013-04-30", 30), (3, 12), (18, 366));
    is(eu("2013-01-12", "2013-04-30", 31), (3, 12), (19, 366));
    let years = |day| time("2012-02-20", "2013-02-28", Time::Eu(Unit::Years { day })).0;
    is(years(28), (1, 1), (8, 365));
    // The 29th of February 2012 is reached, and lies in the year that ends there.
    is(years(31), (1, 1), (9, 366));
}

// Regulation Z (12 CFR 1026), appendix J, (b)(3)(iv) and (b)(5)(ii): "If a series of payments (or advances) is scheduled for the last day of each month, months shall be measured from the last day of the given month to the last day of another month. If payments (or advances) are scheduled for the 29th or 30th of each month, the last day of February shall be used when applicable."
#[test]
fn the_last_of_a_short_month_in_the_us() {
    let us = |to, day| {
        let (whole, part) = time("2025-01-10", to, Time::Us(months(day)));
        (whole.over, part.over, part.under)
    };
    assert_eq!(us("2025-04-30", 30), (3, 20, 30));
    assert_eq!(us("2025-04-30", 31), (3, 21, 30));
    assert_eq!(us("2025-05-30", 30), (4, 20, 30));
    assert_eq!(us("2025-02-28", 28), (1, 18, 30));
    assert_eq!(us("2025-02-28", 30), (1, 20, 30));
    assert_eq!(us("2025-02-28", 31), (1, 21, 30));
    // Another day than the one that was agreed is itself.
    assert_eq!(us("2025-04-15", 30), (3, 5, 30));

    // Repaid on the 30th, from the 30th of January on or from the 28th of February. The rates were reckoned from the equation with mpmath, each payment k months and 20 days after the 10th of January; the 28th of February is one of them.
    let rate = |lent: i64, payment, first: usize, count, time: Time| {
        let step = Step::Months { months: 1, day: 30 };
        let all = dates(day("2025-01-30"), step, first + count).unwrap();
        let mut flows = vec![flow(day("2025-01-10"), -lent)];
        flows.extend(all[first..].iter().map(|date| flow(*date, payment)));
        let found = xirr(&flows, &time, Way::HalfUp.digits(8)).unwrap();
        found.only().unwrap()
    };
    let (us, eu) = (|day| Time::Us(months(day)), |day| Time::Eu(months(day)));
    assert_eq!(rate(2000_00, 200_00, 1, 12, us(30)), d("0.31597990"));
    assert_eq!(rate(500_00, 90_00, 1, 6, us(30)), d("0.22507235"));
    assert_eq!(rate(2000_00, 200_00, 1, 12, eu(30)), d("0.36686590"));
    // For the last of each month it is less, by more than the 1/8 of a point that § 1026.22 allows for the second.
    assert_eq!(
        rate(2000_00, 200_00, 1, 12, us(31)).round(Way::HalfUp.digits(4)),
        Ok(d("0.3153"))
    );
    assert_eq!(
        rate(500_00, 90_00, 1, 6, us(31)).round(Way::HalfUp.digits(4)),
        Ok(d("0.2242"))
    );
}

/// So many payments, each a step after the one before.
fn series(first: &str, step: Step, count: usize, amount: i64) -> Vec<Flow> {
    let all = dates(day(first), step, count).unwrap();
    all.into_iter().map(|date| flow(date, amount)).collect()
}

// Regulation Z (12 CFR 1026, edition of 1 January 2024), appendix J, (c): every example there, with the rate that is printed.
#[test]
fn annual_percentage_rates_of_the_us() {
    let on = |day| Step::Months { months: 1, day };
    let every = |months, day| Step::Months { months, day };
    let weeks = |n: u32| Step::Days(7 * n);
    let quarters = Unit::Months { months: 3, day: 1 };
    let two = Unit::Months { months: 2, day: 1 };
    let half = Unit::HalfMonths { day: 16 };
    let years = |day| Unit::Years { day };
    let one = |date, amount| vec![flow(day(date), amount)];
    // The 1st and the 16th, 24 times.
    let twice = [
        series("1978-03-01", on(1), 12, 219_17),
        series("1978-03-16", on(16), 12, 219_17),
    ];
    // The mortgage: the same for 12 months at a time.
    let mortgage = [
        291_81, 300_18, 308_78, 317_61, 326_65, 335_92, 345_42, 355_15, 365_12, 375_33, 385_76,
        385_42, 385_03, 384_62, 384_17, 383_67, 383_13, 382_54, 381_90, 381_20, 380_43, 379_60,
        378_68, 377_69, 376_60, 375_42, 374_13, 372_72, 371_18, 369_50,
    ];
    let mut varying = series("1978-06-01", on(1), 360, 0);
    for (at, one) in varying.iter_mut().enumerate() {
        one.amount = mortgage[at / 12];
    }
    let all = [
        (
            "(c)(1)(i)",
            months(10),
            one("1978-01-10", -5000_00),
            vec![series("1978-02-10", on(10), 24, 230_00)],
            "0.0969",
        ),
        (
            "(c)(1)(ii)",
            months(1),
            one("1978-02-10", -6000_00),
            vec![series("1978-04-01", on(1), 36, 200_00)],
            "0.1182",
        ),
        (
            "(c)(1)(iii)",
            half,
            one("1978-02-23", -5000_00),
            twice.to_vec(),
            "0.1034",
        ),
        (
            "(c)(1)(iv)",
            quarters,
            one("1978-05-23", -10000_00),
            vec![series("1978-10-01", every(3, 1), 40, 385_00)],
            "0.0897",
        ),
        (
            "(c)(1)(v)",
            Unit::Weeks(1),
            one("1978-03-20", -500_00),
            vec![series("1978-04-21", weeks(1), 30, 17_60)],
            "0.1496",
        ),
        (
            "(c)(2)(i)",
            months(10),
            one("1978-01-10", -5000_00),
            vec![
                one("1978-02-10", 250_00),
                series("1978-03-10", on(10), 23, 230_00),
            ],
            "0.1008",
        ),
        (
            "(c)(2)(ii)",
            Unit::Weeks(4),
            one("1978-03-18", -400_00),
            vec![
                one("1978-04-20", 39_50),
                series("1978-05-18", weeks(4), 11, 38_31),
            ],
            "0.2850",
        ),
        (
            "(c)(3)(i)",
            months(10),
            one("1978-01-10", -5000_00),
            vec![
                series("1978-02-10", on(10), 23, 230_00),
                one("1980-01-10", 280_00),
            ],
            "0.1050",
        ),
        (
            "(c)(3)(ii)",
            Unit::Weeks(2),
            one("1978-04-03", -200_00),
            vec![
                series("1978-04-11", weeks(2), 19, 9_50),
                one("1979-01-02", 30_00),
            ],
            "0.1222",
        ),
        (
            "(c)(4)(i)",
            months(10),
            one("1978-01-10", -5000_00),
            vec![
                one("1978-02-10", 250_00),
                series("1978-03-10", on(10), 22, 230_00),
                one("1980-01-10", 280_00),
            ],
            "0.1090",
        ),
        (
            "(c)(4)(ii)",
            two,
            one("1978-01-10", -8000_00),
            vec![
                one("1978-03-01", 449_36),
                series("1978-05-01", every(2, 1), 18, 465_00),
                one("1981-05-01", 200_00),
            ],
            "0.0730",
        ),
        (
            "(c)(5)(ii)",
            Unit::Months { months: 6, day: 15 },
            one("1978-07-15", -1000_00),
            vec![one("1979-01-15", 1044_00)],
            "0.0880",
        ),
        (
            "(c)(5)(iii)",
            years(17),
            one("1978-07-17", -1000_00),
            vec![one("1980-01-17", 1135_19)],
            "0.0876",
        ),
        (
            "(c)(5)(iv)",
            years(3),
            one("1978-01-03", -1000_00),
            vec![one("1980-01-03", 1240_00)],
            "0.1136",
        ),
        // Four series, each beginning 2 weeks late.
        (
            "(c)(6)(i)",
            Unit::Weeks(4),
            one("1978-01-25", -2135_00),
            vec![
                series("1978-02-20", weeks(4), 9, 100_00),
                series("1978-11-13", weeks(4), 6, 100_00),
                series("1979-05-14", weeks(4), 6, 100_00),
                series("1979-11-12", weeks(4), 3, 100_00),
            ],
            "0.1200",
        ),
        (
            "(c)(6)(ii)",
            months(15),
            one("1978-03-03", -7350_00),
            vec![
                series("1978-09-15", on(15), 3, 1000_00),
                one("1979-03-15", 2000_00),
                series("1979-09-15", on(15), 3, 750_00),
                one("1980-02-01", 1000_00),
            ],
            "0.1022",
        ),
        (
            "(c)(6)(iii)",
            months(1),
            one("1978-04-10", -39688_56),
            vec![varying],
            "0.0980",
        ),
        (
            "(c)(7)(i)",
            months(10),
            [
                one("1979-04-10", -20000_00),
                one("1979-06-12", -20000_00),
                one("1979-09-18", -20000_00),
            ]
            .concat(),
            vec![series("1979-12-10", on(10), 240, 612_36)],
            "0.1025",
        ),
    ];
    for (name, unit, lent, paid, rate) in all {
        let flows = [lent, paid.concat()].concat();
        let found = xirr(&flows, &Time::Us(unit), Way::HalfUp.digits(4)).unwrap();
        assert_eq!(found.only(), Ok(d(rate)), "{name}");
    }

    // (c)(5)(i): less than a year and repaid at once, 255 days, which are the unit-period then: (b)(5)(vi). So it is a rate for one period, times 365 / 255.
    let days = count(day("1978-01-03"), day("1978-09-15"), &DayCount::Act365).unwrap();
    assert_eq!((days.over, days.under), (255, 365));
    let found = irr(&[-1000_00, 1080_00], Way::HalfUp.digits(20)).unwrap();
    let yearly = found.only().unwrap() * d("365") / d("255");
    assert_eq!(yearly.round(Way::HalfUp.digits(4)), Ok(d("0.1145")));

    // (c)(7)(ii): a student loan, paid out over years in which payments are already made. Two rates fit, and the one that is printed is the one an iteration from any usual estimate finds.
    let lent = [
        series("1978-09-05", every(12, 5), 4, -1800_00),
        series("1979-01-05", every(12, 5), 4, -1000_00),
    ];
    let flows = [lent.concat(), series("1978-07-01", on(1), 50, 240_00)].concat();
    let found = xirr(&flows, &Time::Us(months(1)), Way::HalfUp.digits(4)).unwrap();
    assert_eq!(found.only(), Err(Error::SeveralRates));
    assert_eq!(found.rates.len(), 2);
    for estimate in ["0", "0.1", "0.36", "1"] {
        assert_eq!(found.near(d(estimate)), Ok(d("0.3204")));
    }
    assert_eq!(found.near(d("9")), Ok(found.rates[1]));
}
