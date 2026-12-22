//! Examples somebody published, with their results. Where from stands with each.

use finmath::*;
use jiff::Span as Days;

use crate::{CENT, d, day, loan};

/// Rounded as published, to a multiple of so many of the smallest unit.
fn about(amount: i64, to: i64) -> i64 {
    Decimal::from(amount).money(Way::HalfUp.to(to)).unwrap() / to
}

// ISDA, "EMU and Market Conventions: Recent Developments" (1998), section 4.
#[test]
fn isda_day_counts() {
    let icma = |coupon, months, on| DayCount::ActActIcma {
        coupon: day(coupon),
        months,
        day: on,
    };
    // from, to, ISDA, ICMA, AFB
    let all = [
        (
            "2003-11-01",
            "2004-05-01",
            0.497_724_380_567,
            icma("2003-11-01", 6, 1),
            0.5,
            0.497_267_759_563,
        ),
        (
            "1999-02-01",
            "1999-07-01",
            0.410_958_904_110,
            icma("1999-07-01", 12, 1),
            0.410_958_904_110,
            0.410_958_904_110,
        ),
        (
            "1999-07-01",
            "2000-07-01",
            1.001_377_348_600,
            icma("1999-07-01", 12, 1),
            1.0,
            1.0,
        ),
        (
            "2002-08-15",
            "2003-07-15",
            0.915_068_493_151,
            icma("2003-07-15", 6, 15),
            0.915_760_869_565,
            0.915_068_493_151,
        ),
        (
            "2003-07-15",
            "2004-01-15",
            0.504_004_790_778,
            icma("2003-07-15", 6, 15),
            0.5,
            0.504_109_589_041,
        ),
        (
            "1999-07-30",
            "2000-01-30",
            0.503_892_506_924,
            icma("1999-07-30", 6, 30),
            0.5,
            0.504_109_589_041,
        ),
        (
            "2000-01-30",
            "2000-06-30",
            0.415_300_546_448,
            icma("2000-01-30", 6, 30),
            0.417_582_417_582,
            0.415_300_546_448,
        ),
    ];
    for (from, to, isda, how, icma, afb) in all {
        let part = |how| {
            let span = count(day(from), day(to), &how).unwrap();
            span.over as f64 / span.under as f64
        };
        assert!((part(DayCount::ActActIsda) - isda).abs() < 1e-11, "{from}");
        assert!(
            (part(how.clone()) - icma).abs() < 1e-11,
            "{from} {}",
            part(how)
        );
        assert!((part(DayCount::ActActAfb) - afb).abs() < 1e-11, "{from}");
    }
    let first = count(day("2003-11-01"), day("2004-05-01"), &DayCount::ActActIsda).unwrap();
    assert_eq!((first.over, first.under), (61 * 366 + 121 * 365, 365 * 366));
}

// SIX Swiss Exchange, "Guide to the Calculation of Accrued Interest on SWXess", figures 2 and 4.
#[test]
fn accrued_interest_of_the_swiss_exchange() {
    let icma = |coupon, months, on| DayCount::ActActIcma {
        coupon: day(coupon),
        months,
        day: on,
    };
    let half = count(
        day("2024-10-22"),
        day("2025-01-15"),
        &icma("2024-10-22", 6, 22),
    )
    .unwrap();
    assert_eq!((half.days, half.over, half.under), (85, 85, 2 * 182));
    let short = count(
        day("2023-02-01"),
        day("2023-05-05"),
        &icma("2023-07-01", 12, 1),
    )
    .unwrap();
    assert_eq!((short.over, short.under), (93, 365));
}

// gov.uk, "Late commercial payments: charging interest and debt recovery": 1000 at 8.5 % are 85 a year, 0.23 a day, 11.50 after 50 days.
#[test]
fn late_commercial_payment() {
    let due = day("2026-03-01");
    let paid = due + Days::new().days(50);
    let balance = [Balance {
        from: due,
        amount: 1000_00,
    }];
    let rate = [Rate {
        from: due,
        rate: d("0.085"),
    }];
    let each = Each::Day(Way::HalfUp.digits(0), CENT);
    let all = accrue(due, paid, &balance, &rate, &DayCount::Act365, &[], each).unwrap();
    assert_eq!(all.interest, 11_50);
    let total = accrue(
        due,
        paid,
        &balance,
        &rate,
        &DayCount::Act365,
        &[],
        Each::Total(CENT),
    );
    assert_eq!(total.unwrap().interest, 11_64);
}

// Agencia Tributaria, "Manual práctico de Renta 2023", chapter 18: interest on deductions to be paid back; the first day after the last on which it was due counts, and the day it is paid.
#[test]
fn interest_of_the_spanish_tax_office() {
    let rates = [
        ("2015-01-01", "0.04375"),
        ("2016-01-01", "0.0375"),
        ("2023-01-01", "0.040625"),
    ];
    let terms = LateTerms {
        rates: LateRates::ByDate(
            rates
                .map(|(from, rate)| Rate {
                    from: day(from),
                    rate: d(rate),
                })
                .to_vec(),
        ),
        days: DayCount::ActActIsda,
        grace: Grace::FromDue(0),
        compound: vec![],
        limit: None,
        fee: None,
        parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal],
        order: Order::Oldest,
        rounding: CENT,
    };
    let claim = |due, amount| Claim {
        item: amount as usize,
        due: day(due),
        part: Part::Principal,
        amount,
        bears: true,
    };
    let claims = [claim("2023-06-30", 1356_00), claim("2015-06-30", 900_00)];
    let all = late(&claims, &[], day("2024-07-01"), &terms).unwrap();
    let charged: Vec<i64> = all.claims.iter().map(|one| one.charged).collect();
    assert_eq!(charged, [55_31, 310_94]);
}

// The same example cut at New Year: 184 days / 365 and 183 days / 366.
#[test]
fn interest_of_the_spanish_tax_office_by_year() {
    let all = accrue(
        day("2023-07-01"),
        day("2024-07-02"),
        &[Balance {
            from: day("2023-07-01"),
            amount: 1356_00,
        }],
        &[Rate {
            from: day("2023-01-01"),
            rate: d("0.040625"),
        }],
        &DayCount::ActActIsda,
        &[],
        Each::Piece(CENT),
    );
    let pieces: Vec<_> = all
        .unwrap()
        .pieces
        .iter()
        .map(|p| {
            (
                Decimal::from(p.span.over) / Decimal::from(p.span.under),
                p.interest,
            )
        })
        .collect();
    assert_eq!(
        pieces,
        [(d("184") / d("365"), d("2777")), (d("0.5"), d("2754"))]
    );
}

// 中国人民银行公告〔2021〕第3号, annex: examples 1 to 3.
#[test]
fn yearly_rates_of_the_bank_of_china() {
    let four = Way::HalfUp.digits(4);
    let fine = Way::HalfEven.digits(18);
    let yearly = |amounts: &[i64], year| {
        let one = irr(amounts, fine).unwrap().only().unwrap();
        let to = |quote| {
            convert(one, Quote::Periodic(year), quote, four)
                .unwrap()
                .to_string()
        };
        (to(Quote::Effective), to(Quote::Nominal(year)))
    };
    assert_eq!(yearly(&[-100_000_00, 0, 110_000_00], 1).0, "0.0488");
    let mut twenty_years = vec![6599_60; 241];
    twenty_years[0] = -1_000_000_00;
    assert_eq!(yearly(&twenty_years, 12), ("0.0512".into(), "0.05".into()));
    let mut fee = vec![8833_30; 13];
    fee[0] = -99_000_00;
    assert_eq!(yearly(&fee, 12), ("0.1358".into(), "0.128".into()));

    // The instalment of example 2 to ten cents.
    let mut what = loan(1_000_000_00, "2026-01-31", "2026-02-28", 240, "0.05");
    what.due = Due::Every {
        first: day("2026-02-28"),
        step: Step::Months { months: 1, day: 31 },
        count: 240,
    };
    what.round_instalment = Way::HalfUp.to(10);
    let made = plan(&what).unwrap();
    assert_eq!((made.levels.len(), made.levels[0].amount), (1, 6599_60));
    assert_eq!(made.rows[0].interest, 4166_67);
}

// Microsoft's examples for IRR, XIRR, PMT, FV, PV, NPER, RATE, EFFECT, NOMINAL, and LibreOffice's for EFFECT.
#[test]
fn spreadsheet_examples() {
    let flows = [
        -70_000_00, 12_000_00, 15_000_00, 18_000_00, 21_000_00, 26_000_00,
    ];
    let three = Way::HalfEven.digits(3);
    for (years, rate) in [(3, "-0.444"), (5, "-0.021"), (6, "0.087")] {
        assert_eq!(irr(&flows[..years], three).unwrap().only(), Ok(d(rate)));
    }
    let dated = [
        ("2008-01-01", -10_000_00),
        ("2008-03-01", 2_750_00),
        ("2008-10-30", 4_250_00),
        ("2009-02-15", 3_250_00),
        ("2009-04-01", 2_750_00),
    ];
    let dated = dated.map(|(date, amount)| Flow {
        date: day(date),
        amount,
    });
    let time = Time::Days(DayCount::Act365);
    let found = xirr(&dated, &time, Way::HalfEven.digits(8)).unwrap();
    assert_eq!(found.only(), Ok(d("0.37336253"))); // Microsoft: 0.373362535, by pyxirr 0.37336253351

    let month = |rate: &str| d(rate) / d("12");
    let of = |rate, count: &str, payment, present, future, first| Annuity {
        rate,
        count: d(count),
        payment,
        present,
        future,
        first,
    };
    assert_eq!(
        of(month("0.08"), "10", 0, 10_000_00, 0, false).payment(CENT),
        Ok(-1037_03)
    );
    assert_eq!(
        of(month("0.08"), "10", 0, 10_000_00, 0, true).payment(CENT),
        Ok(-1030_16)
    );
    assert_eq!(
        of(month("0.06"), "216", 0, 0, 50_000_00, false).payment(CENT),
        Ok(-129_08)
    );
    assert_eq!(
        of(month("0.06"), "10", -200_00, -500_00, 0, true).future(CENT),
        Ok(2581_40)
    );
    assert_eq!(
        of(month("0.12"), "12", -1000_00, 0, 0, false).future(CENT),
        Ok(12_682_50)
    );
    assert_eq!(
        of(month("0.11"), "35", -2000_00, 0, 0, true).future(CENT),
        Ok(82_846_25)
    );
    assert_eq!(
        of(month("0.08"), "240", 500_00, 0, 0, false).present(CENT),
        Ok(-59_777_15)
    );
    let nine = Way::HalfEven.digits(7);
    let years =
        |future, first| of(month("0.12"), "0", -100_00, -1000_00, future, first).count(nine);
    assert_eq!(years(10_000_00, true), Ok(d("59.6738657")));
    assert_eq!(years(10_000_00, false), Ok(d("60.0821229")));
    assert_eq!(years(0, false), Ok(d("-9.578594"))); // -9.57859404
    let rate = of(d("0"), "48", -200_00, 8000_00, 0, false).rate(Way::HalfEven.digits(8));
    assert_eq!(rate.unwrap().only().unwrap() * d("12"), d("0.09241764")); // 9.24 %

    let quotes = (Quote::Nominal(4), Quote::Effective);
    assert_eq!(
        convert(d("0.0525"), quotes.0, quotes.1, Way::HalfEven.digits(7)),
        Ok(d("0.0535427"))
    );
    assert_eq!(
        convert(d("0.053543"), quotes.1, quotes.0, Way::HalfEven.digits(8)),
        Ok(d("0.05250032"))
    );
    assert_eq!(
        convert(d("0.0975"), quotes.0, quotes.1, Way::HalfEven.digits(4)),
        Ok(d("0.1011"))
    );
}

fn asset(cost: i64, residual: i64, method: Method, first: First) -> Asset {
    Asset {
        cost,
        residual,
        start: day("2026-01-01"),
        method,
        first,
        changes: vec![],
        sale: None,
        carry: Carry::Exact(CENT),
    }
}

fn yearly(what: &Asset) -> Vec<i64> {
    let made = depreciate(what).unwrap();
    years(&made.rows, 1)
        .unwrap()
        .iter()
        .map(|year| year.amount)
        .collect()
}

// Microsoft's examples for SLN, SYD and DDB, and those of the guidance to the Chinese standard on fixed assets for double declining with two straight years.
#[test]
fn depreciation_by_year() {
    let straight = asset(
        30_000_00,
        7_500_00,
        Method::Straight { months: 120 },
        First::Same,
    );
    assert_eq!(yearly(&straight), [2250_00; 10]);
    let digits = Method::Digits {
        years: 10,
        rising: false,
    };
    let digits = yearly(&asset(30_000_00, 7_500_00, digits, First::Same));
    assert_eq!((digits[0], digits[9]), (4090_91, 409_09));
    let declining = |months, factor, then| Method::Declining {
        months,
        factor: d(factor),
        pace: Pace::YearOfUse,
        then,
    };
    let double = yearly(&asset(
        2400_00,
        300_00,
        declining(120, "2", Then::Rest),
        First::Same,
    ));
    assert_eq!((double[0], double[1]), (480_00, 384_00));
    let less = yearly(&asset(
        2400_00,
        300_00,
        declining(120, "1.5", Then::Rest),
        First::Same,
    ));
    assert_eq!(less[1], 306_00);
    let last_two = asset(
        50_000_00,
        2_000_00,
        declining(60, "2", Then::Months(24)),
        First::Same,
    );
    assert_eq!(
        yearly(&last_two),
        [20_000_00, 12_000_00, 7_200_00, 4_400_00, 4_400_00]
    );
}

// Publication 946 (2025) of the IRS, tables A-1 and A-2: percent of the cost for each year, cut to 2 digits there.
#[test]
fn depreciation_tables_of_the_irs() {
    let half = [
        (3, "2", &[3333, 4445, 1481, 741][..]),
        (5, "2", &[2000, 3200, 1920, 1152, 1152, 576]),
        (7, "2", &[1429, 2449, 1749, 1249, 893, 892, 893, 446]),
        (
            10,
            "2",
            &[1000, 1800, 1440, 1152, 922, 737, 655, 655, 656, 655, 328],
        ),
        (
            15,
            "1.5",
            &[
                500, 950, 855, 770, 693, 623, 590, 590, 591, 590, 591, 590, 591, 590, 591, 295,
            ],
        ),
    ];
    let quarter = [
        (3, "2", &[5833, 2778, 1235, 154][..]),
        (5, "2", &[3500, 2600, 1560, 1101, 1101, 138]),
        (7, "2", &[2500, 2143, 1531, 1093, 875, 874, 875, 109]),
        (
            10,
            "2",
            &[1750, 1650, 1320, 1056, 845, 676, 655, 655, 656, 655, 82],
        ),
    ];
    let tables = half.iter().map(|one| (First::MiddleOfYear(1), one));
    let tables = tables.chain(quarter.iter().map(|one| (First::MiddleOfQuarter(1), one)));
    for (first, (life, factor, percent)) in tables {
        let method = Method::Declining {
            months: life * 12,
            factor: d(factor),
            pace: Pace::BusinessYear(1),
            then: Then::Straight,
        };
        let mut what = asset(10_000, 0, method, first);
        what.start = day("2026-02-17");
        let made = yearly(&what);
        assert_eq!(made.len(), percent.len(), "{life}");
        for (one, two) in made.iter().zip(*percent) {
            assert!((one - two).abs() <= 1, "{life} years: {made:?} {percent:?}");
        }
    }
}

fn lease_of(payments: Vec<i64>, advance: bool, rate: &str, years: u32) -> Lease {
    Lease {
        start: day("2026-01-01"),
        step: Step::Months { months: 12, day: 1 },
        payments,
        advance,
        rate: d(rate),
        compound: Compound::Effective(1),
        prepaid: 0,
        costs: 0,
        restoring: 0,
        incentives: 0,
        cost: Cost::Straight(years),
        changes: vec![],
        carry: Carry::Exact(CENT),
    }
}

// IFRS 16, illustrative example 13: a lease whose term becomes longer. The example shows whole units of what it reckons with all digits; its right of use goes down by a rounded amount.
#[test]
fn ifrs_16_example_13() {
    let mut what = lease_of(vec![50_000_00; 10], true, "0.05", 10);
    (what.costs, what.incentives) = (20_000_00, 5_000_00);
    let mut payments = vec![50_000_00; 4];
    payments.extend([55_000_00; 5]);
    what.changes = vec![LeaseChange {
        period: 7,
        new: Some(New {
            cut: None,
            payments,
            rate: d("0.06"),
            cost: Cost::Straight(9),
        }),
        paid: 0,
    }];
    let made = lease(&what).unwrap();
    assert_eq!(
        (about(made.liability, 100), about(made.asset, 100)),
        (355_391, 420_391)
    );
    let closing: Vec<i64> = made
        .rows
        .iter()
        .map(|row| about(row.closing, 100))
        .collect();
    let wanted = [
        373_161, 339_319, 303_785, 266_474, 227_297, 186_162, 347_864, 315_736, 281_680, 245_581,
        202_016, 155_837, 106_887, 55_000, 0,
    ];
    // 227,297.53 and 10,823.69 stand there without what is behind the point.
    for (one, wanted) in closing.iter().zip(wanted) {
        assert_eq!(*one, if wanted == 227_297 { 227_298 } else { wanted });
    }
    let assets = [
        378_352, 336_313, 294_274, 252_235, 210_196, 168_157, 320_150, 280_131, 240_112, 200_093,
        160_074, 120_055, 80_036, 40_018, 0,
    ];
    for (row, wanted) in made.rows.iter().zip(assets) {
        assert!(
            (about(row.asset, 100) - wanted).abs() <= 1,
            "{row:?} {wanted}"
        );
    }
    let interest = made.rows.iter().map(|row| about(row.interest, 100));
    let wanted = [
        17_770, 16_158, 14_466, 12_689, 10_824, 8_865, 19_690, 17_872, 15_944, 13_901, 11_435,
        8_821, 6_050, 3_113, 0,
    ];
    assert!(interest.eq(wanted));
    // 378,173.60 - 186,162.40; the example takes one rounded number from the other: 192,012.
    assert_eq!(about(made.altered[0].adjusted, 100), 192_011);
    assert_eq!(made.altered[0].gain, 0);
}

// Example 14A: payments that follow an index.
#[test]
fn ifrs_16_example_14() {
    let mut what = lease_of(vec![50_000_00; 10], true, "0.05", 10);
    what.changes = vec![LeaseChange {
        period: 3,
        new: Some(New {
            cut: None,
            payments: vec![54_000_00; 8],
            rate: d("0.05"),
            cost: Cost::Straight(8),
        }),
        paid: 0,
    }];
    let made = lease(&what).unwrap();
    assert_eq!(about(made.asset, 100), 405_391);
    let first = &made.rows[..2];
    assert_eq!(
        about(first.iter().map(|row| row.interest).sum(), 100),
        33_928
    );
    assert_eq!(
        about(first.iter().map(|row| row.depreciation).sum(), 100),
        81_078
    );
    let new = &made.altered[0];
    assert_eq!(
        (about(new.liability, 100), about(new.adjusted, 100)),
        (339_319, 27_145)
    );
    assert_eq!(about(made.rows[2].opening, 100), 366_464);
}

// Examples 16, 17, 18 and 19: longer, smaller, both, and cheaper.
#[test]
fn ifrs_16_examples_16_to_19() {
    let with = |payment, period, new| {
        let mut what = lease_of(vec![payment; 10], false, "0.06", 10);
        what.changes = vec![LeaseChange {
            period,
            new: Some(new),
            paid: 0,
        }];
        lease(&what).unwrap()
    };
    let units = |amount| about(amount, 100);

    let new = New {
        cut: None,
        payments: vec![100_000_00; 8],
        rate: d("0.07"),
        cost: Cost::Straight(8),
    };
    let longer = with(100_000_00, 7, new).altered[0];
    assert_eq!(
        (units(longer.liability), units(longer.adjusted)),
        (346_511, 250_619)
    );

    let cut = Cut {
        asset: d("0.5"),
        liability: Kept::Share(d("0.5")),
    };
    let new = New {
        cut: Some(cut),
        payments: vec![30_000_00; 5],
        rate: d("0.05"),
        cost: Cost::Straight(5),
    };
    let smaller = with(50_000_00, 6, new);
    let altered = smaller.altered[0];
    assert_eq!(
        (units(altered.asset), units(altered.liability)),
        (184_002, 210_618)
    );
    assert_eq!(
        (units(altered.asset_cut), units(altered.liability_cut)),
        (92_001, 105_309)
    );
    assert_eq!(
        (units(altered.gain), units(altered.adjusted)),
        (13_308, 24_575)
    );
    assert_eq!(units(smaller.rows[5].opening), 129_884);

    let cut = Cut {
        asset: d("0.6"),
        liability: Kept::Payments(vec![100_000_00; 3]),
    };
    let new = New {
        cut: Some(cut),
        payments: vec![150_000_00; 3],
        rate: d("0.07"),
        cost: Cost::Straight(3),
    };
    let both = with(100_000_00, 6, new);
    let altered = both.altered[0];
    assert_eq!(
        (units(altered.asset), units(altered.liability)),
        (368_004, 421_236)
    );
    // The example takes 147,202 and 6,733 from numbers it had rounded.
    assert_eq!(
        (units(altered.asset_cut), units(altered.liability_cut)),
        (147_202, 153_935)
    );
    assert!((units(altered.gain) - 6_733).abs() <= 1);
    assert_eq!(units(both.rows[5].opening), 393_647);
    // 220,802 - 4,870 + 131,216 = 347,148; not rounded in between it is 347,148.82.
    assert_eq!(
        units(altered.asset - altered.asset_cut + altered.to_asset),
        347_149
    );
    let closing: Vec<i64> = both.rows[5..]
        .iter()
        .map(|row| units(row.closing))
        .collect();
    assert_eq!(closing, [271_203, 140_187, 0]);

    let new = New {
        cut: None,
        payments: vec![95_000_00; 5],
        rate: d("0.07"),
        cost: Cost::Straight(5),
    };
    let cheaper = with(100_000_00, 6, new);
    assert_eq!(units(cheaper.rows[5].opening), 389_519);
    // 389,518.76 - 421,236.38, in the example again of rounded numbers: 31,717.
    assert_eq!(units(cheaper.altered[0].adjusted), -31_718);
}

// IFRS 9, implementation guidance B.26 and B.27; HMRC, Corporate Finance Manual CFM21650, examples 1 and 2.
#[test]
fn amortised_cost() {
    let table = |amount: i64, flows: &[i64], rate: Option<&str>, carry| {
        let start = day("2026-01-01");
        let dates = dates(
            day("2027-01-01"),
            Step::Months { months: 12, day: 1 },
            flows.len(),
        )
        .unwrap();
        let flows = dates.iter().zip(flows).map(|(date, amount)| Flow {
            date: *date,
            amount: amount * 100,
        });
        let what = Amortise {
            start,
            amount: amount * 100,
            flows: flows.collect(),
            rate: rate.map(d),
            compound: Compound::Effective(1),
            carry,
        };
        let made = amortise(&what).unwrap();
        let interest: Vec<i64> = made
            .rows
            .iter()
            .map(|row| about(row.interest, 100))
            .collect();
        (made.rate.round(Way::HalfUp.digits(4)).unwrap(), interest)
    };
    let exact = Carry::Exact(CENT);
    // The standard has 113 for 113.502 in the fourth year.
    let bond = table(1000, &[59, 59, 59, 59, 1309], None, exact);
    assert_eq!(bond, (d("0.1"), vec![100, 104, 109, 114, 119]));
    // And 133 for 132.43 in the last, as it goes on from rounded amounts.
    let stepped = table(1250, &[75, 100, 125, 150, 1455], None, exact);
    assert_eq!(stepped, (d("0.1001"), vec![125, 130, 133, 134, 132]));
    let hmrc = table(
        95_788,
        &[5000, 5000, 5000, 5000, 105_000],
        Some("0.06"),
        exact,
    );
    assert_eq!(hmrc.1, [5747, 5792, 5840, 5890, 5943]);
    let nought = table(100_000, &[0, 121_000], None, exact);
    assert_eq!(nought, (d("0.1"), vec![10_000, 11_000]));
}

// "Financial Accounting" (Lumen, on LibreTexts), 7.2 and 7.3.
#[test]
fn cost_of_stock() {
    let layer = |quantity: &str, cost| Layer {
        quantity: d(quantity),
        cost,
    };
    let moves = [
        Move::In(layer("200", 3000_00)),
        Move::Out(d("300")),
        Move::In(layer("100", 1700_00)),
        Move::Out(d("250")),
        Move::In(layer("300", 6000_00)),
    ];
    let cents = Some(Way::HalfUp.digits(0));
    let out = |method| {
        let made = stock(&[layer("300", 3000_00)], &moves, method, CENT).unwrap();
        let sold = made.rows[1].cost + made.rows[3].cost;
        (sold, made.left.iter().map(|layer| layer.cost).sum::<i64>())
    };
    assert_eq!(out(StockMethod::First), (6850_00, 6850_00));
    assert_eq!(out(StockMethod::Moving { unit: cents }), (7017_50, 6682_50));
    assert_eq!(out(StockMethod::Period { unit: cents }).0, 8371_00);
}

// Microsoft's example for DB: 1,000,000 to 100,000 in 6 years, 7 months in the first; the rate is rounded to 3 digits.
#[test]
fn fixed_declining_balance() {
    let rate = Annuity {
        rate: d("0"),
        count: d("6"),
        payment: 0,
        present: -1_000_000_00,
        future: 100_000_00,
        first: false,
    };
    let rate = -rate.rate(Way::HalfUp.digits(3)).unwrap().only().unwrap();
    assert_eq!(rate, d("0.319"));
    let method = Method::Declining {
        months: 72,
        factor: rate * d("6"),
        pace: Pace::BusinessYear(1),
        then: Then::Stays,
    };
    let mut what = asset(1_000_000_00, 0, method, First::Same);
    what.start = day("2026-06-10");
    let wanted = [
        186_083_33, 259_639_42, 176_814_44, 120_410_64, 81_999_64, 55_841_76, 15_845_10,
    ];
    // A year is the difference of two rounded amounts here.
    for (one, two) in yearly(&what).iter().zip(wanted) {
        assert!((one - two).abs() <= 1, "{one} {two}");
    }
}

// The "rule of 78": of the interest of a year 12/78 belong to the first month, 11/78 to the second.
#[test]
fn rule_of_78() {
    let mut what = loan(6500_00, "2026-01-01", "2026-02-01", 12, "0.12");
    what.interest = Interest::Flat {
        year: 12,
        broken: Broken::Whole,
        spread: Spread::Digits,
    };
    let made = plan(&what).unwrap();
    assert_eq!(made.interest, 780_00);
    let interest: Vec<i64> = made.rows.iter().map(|row| row.interest).collect();
    assert_eq!(
        interest,
        (1..=12)
            .rev()
            .map(|digit| digit * 10_00)
            .collect::<Vec<_>>()
    );
    assert!(made.rows[..11].iter().all(|row| row.payment == 606_67));
    assert_eq!(made.rows[11].payment, 606_63);
}

// How numbers are shown, down to the smallest and up to the largest there are; width and signs as Rust has them for its own.
#[test]
fn numbers_as_text() {
    for (text, shown) in [
        ("0.045", "0.045"),
        ("-1.50", "-1.5"),
        ("12e3", "12000"),
        ("0e500", "0"),
        ("120e997", &format!("12{}", "0".repeat(998))),
    ] {
        assert_eq!(d(text).to_string(), shown);
        assert_eq!(format!("{:?}", d(text)), shown);
        assert_eq!(d(shown), d(text));
    }
    // More noughts than 1000 are not written out; so much comes only of reckoning, and is not read.
    let (small, large) = (d("1.5e-900") * d("1e-300"), d("-1.5e900") * d("1e300"));
    assert_eq!(small.to_string(), "1.5e-1200");
    assert_eq!(large.to_string(), "-1.5e1200");
    assert_eq!("1.5e-1200".parse::<Decimal>(), Err(Error::BadNumber));
    let one = d("12.5");
    assert_eq!(
        format!("{one:>8}|{one:<8}|{one:^8}|"),
        "    12.5|12.5    |  12.5  |"
    );
    assert_eq!(
        format!("{one:+}|{one:08}|{one:+08.2}"),
        "+12.5|000012.5|+0012.50"
    );
    assert_eq!(format!("{:*>9.3}", d("-12.5")), "**-12.500");

    // 67 multiplications were enough for more digits than can be shown one by one.
    let (mut small, mut large, mut rounds) = (d("1e-1000"), d("1e1000"), 0);
    while (small * small).good() && (large * large).good() {
        (small, large) = (small * small, large * large);
        rounds += 1;
        assert_eq!(small.to_string(), format!("1e-{}", 1000_u64 << rounds));
        assert_eq!(large.to_string(), format!("1e{}", 1000_u64 << rounds));
    }
    assert!(rounds > 10, "{rounds}");
}

/// 100,000.00 at 12 %, repaid at the end of each month from the 28th of February on.
fn from_february(start: &str, broken: Broken) -> Loan {
    let mut what = loan(100_000_00, start, "2026-02-28", 6, "0.12");
    what.due = Due::Every {
        first: day("2026-02-28"),
        step: Step::Months { months: 1, day: 31 },
        count: 6,
    };
    what.interest = Interest::Periods { year: 12, broken };
    what
}

// ICMA Rule 251, for a first period that is not a whole one: its share of a whole one, back from the first payment; a longer one is whole ones and a share of the one before them.
#[test]
fn first_period_that_is_not_whole() {
    let first = |start, broken: &Broken| {
        let made = plan(&from_february(start, broken.clone())).unwrap();
        made.rows[0].interest
    };
    let days = Broken::Days(DayCount::Act365);
    for (start, whole, share, by_days) in [
        // 18 of the 28 days since the 31st of January; 18 / 365 of a year.
        ("2026-02-10", 1000_00, 642_86, 591_78),
        ("2026-01-31", 1000_00, 1000_00, 1000_00),
        // A month, and 21 of the 31 days before it; 49 / 365.
        ("2026-01-10", 1000_00, 1677_42, 1610_96),
    ] {
        assert_eq!(first(start, &Broken::Whole), whole, "{start}");
        assert_eq!(first(start, &Broken::Share), share, "{start}");
        assert_eq!(first(start, &days), by_days, "{start}");
    }
}

// Interest that was added in a pause is repaid by all instalments after it. By the formula every schoolbook has: 6 months without paying at 1 % each, then what is owed × i / (1 − (1 + i)^−n).
#[test]
fn interest_added_in_the_middle() {
    let mut what = from_february("2026-01-31", Broken::Whole);
    let Due::Every { count, .. } = &mut what.due else {
        return;
    };
    *count = 12;
    what.pauses = vec![Pause {
        first: 4,
        last: 9,
        interest: Paused::Added,
    }];
    // The same instalment before the pause as if there were 6, since so many are paid.
    let i = 0.01_f64;
    let paid = |owed: f64, n: i32| owed * i / (1.0 - (1.0 + i).powi(-n));
    let level = paid(100_000_00.0, 6).round();
    let mut owed = 100_000_00.0;
    for _ in 0..3 {
        owed += (owed * i).round() - level;
    }
    for _ in 0..6 {
        owed += (owed * i).round();
    }
    let after = paid(owed, 3).round() as i64;

    what.kind = Kind::Equal(Instalment::Standard { year: 12 });
    let made = plan(&what).unwrap();
    let payments: Vec<i64> = made.rows.iter().map(|row| row.payment).collect();
    assert_eq!(payments[..3], [level as i64; 3]);
    assert_eq!(payments[3..9], [0; 6]);
    assert_eq!(payments[9..11], [after; 2]);
    assert!((payments[11] - after).abs() <= 3, "{payments:?}");
    assert_eq!(made.levels.len(), 2);

    what.kind = Kind::EqualPrincipal;
    let made = plan(&what).unwrap();
    let principal: Vec<i64> = made.rows.iter().map(|row| row.principal).collect();
    let third = made.rows[8].closing / 3;
    assert!(
        principal[9..].iter().all(|one| (one - third).abs() <= 2),
        "{principal:?}"
    );
}

// Half a month of interest is owed on the day something is repaid, though the next instalment pays it: 100,000.00 × 1 % × 15 / 31. A new plan made on that day has to have it.
#[test]
fn interest_up_to_an_early_payment() {
    let mut what = loan(100_000_00, "2026-01-01", "2026-02-01", 12, "0.12");
    what.events = vec![Event {
        date: day("2026-01-16"),
        amount: Extra::Principal(10_000_00),
        then: Adjust::Last,
    }];
    let made = plan(&what).unwrap();
    let (early, next) = (&made.rows[0], &made.rows[1]);
    assert_eq!(
        (early.kind, early.interest, early.waiting),
        (RowKind::Early, 0, 0)
    );
    assert_eq!(early.accrued, 483_87);
    // 483.87 and 90,000.00 × 1 % × 16 / 31.
    assert_eq!((next.interest, next.accrued), (948_39, 0));

    // If it is paid on that day, nothing is left.
    what.events[0].amount = Extra::Payment(10_483_87);
    let made = plan(&what).unwrap();
    let early = &made.rows[0];
    assert_eq!(
        (early.interest, early.principal, early.accrued),
        (483_87, 10_000_00, 0)
    );
}

// Double declining, straight for the last 12 of 24 months, in business years that begin in April: 1,200,000 × 2 / 24 for 6 months, 600,000 × 2 / 24 for the next 6, then the 300,000 that are left over the 12 months that are left. No table of an authority was found for a change within a year of use: this is worked out by hand from what `Then::Months` says.
#[test]
fn straight_for_the_last_months() {
    let mut what = asset(
        1_200_000,
        0,
        Method::Declining {
            months: 24,
            factor: d("2"),
            pace: Pace::BusinessYear(4),
            then: Then::Months(12),
        },
        First::Same,
    );
    what.start = day("2024-10-01");
    let amounts = |what: &Asset| -> Vec<i64> {
        let made = depreciate(what).unwrap();
        made.rows.iter().map(|row| row.amount).collect()
    };
    let wanted = [[100_000; 6].as_slice(), &[50_000; 6], &[25_000; 12]].concat();
    assert_eq!(amounts(&what), wanted);

    // The first month half: the last 12 months begin in the middle of one, 11.5 after the beginning.
    what.first = First::Half;
    let made = depreciate(&what).unwrap();
    let parts: Vec<usize> = made.rows.iter().map(|row| row.parts.len()).collect();
    assert_eq!(parts.iter().position(|n| *n == 2), Some(12));
}

// What is lost stops at the residual value, and the steps say so.
#[test]
fn steps_down_to_the_residual_value() {
    let what = asset(
        1_000_00,
        500_00,
        Method::Declining {
            months: 12,
            factor: d("2"),
            pace: Pace::Month,
            then: Then::Stays,
        },
        First::Same,
    );
    let made = depreciate(&what).unwrap();
    // 1/6 each month: 166.67, 138.89, 115.74, and then 96.45 of which 78.70 are left to lose.
    let fourth = &made.rows[3];
    let part = &fourth.parts[0];
    assert_eq!((fourth.amount, fourth.book), (78_70, 500_00));
    assert_eq!(part.month.money(CENT), Ok(96_45));
    assert_eq!(part.lost.money(CENT), Ok(78_70));
    assert!(made.rows[4..].iter().all(|row| row.amount == 0));
}

// An instalment is one thing with two claims, its interest and its principal: one fee, one limit.
#[test]
fn one_late_instalment_of_two_claims() {
    let claim = |item, part, amount| Claim {
        item,
        due: day("2026-01-31"),
        part,
        amount,
        bears: part == Part::Principal,
    };
    let terms = LateTerms {
        rates: LateRates::ByDays(vec![(0, d("0.1"))]),
        days: DayCount::Act365,
        grace: Grace::FromDue(0),
        compound: vec![],
        limit: None,
        fee: Some(Fee::Share(d("0.05"))),
        parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal],
        order: Order::Parts,
        rounding: CENT,
    };
    let fees = |claims: &[Claim], terms: &LateTerms| -> Vec<i64> {
        let made = late(claims, &[], day("2026-03-31"), terms).unwrap();
        made.claims.iter().map(|one| one.fee).collect()
    };
    let one = [
        claim(1, Part::Interest, 100_00),
        claim(1, Part::Principal, 900_00),
    ];
    // 5 % of 1,000.00, once; two instalments have one each.
    assert_eq!(fees(&one, &terms), [50_00, 0]);
    let fixed = LateTerms {
        fee: Some(Fee::Amount(5_00)),
        ..terms.clone()
    };
    assert_eq!(fees(&one, &fixed), [5_00, 0]);
    let two = [
        claim(1, Part::Interest, 100_00),
        claim(2, Part::Principal, 900_00),
    ];
    assert_eq!(fees(&two, &fixed), [5_00, 5_00]);

    // The limit is for the instalment, too: 1 % of 1,000.00, though both claims would bear 14.55 and 1.62.
    let limited = LateTerms {
        limit: Some(Limit::Share(d("0.01"))),
        fee: None,
        ..terms
    };
    let mut both = one;
    both[0].bears = true;
    let made = late(&both, &[], day("2026-03-31"), &limited).unwrap();
    let charged: Vec<i64> = made.claims.iter().map(|one| one.charged).collect();
    assert_eq!(charged.iter().sum::<i64>(), 10_00);
    // Each has its share: 100 and 900 of 1,000.
    assert_eq!(charged, [1_00, 9_00]);
}

// (x − 1.1)³ × 1000: nought three times at the same place, and it goes through it.
#[test]
fn a_rate_that_is_there_three_times() {
    let found = irr(&[1000, -3300, 3630, -1331], Way::HalfUp.digits(6)).unwrap();
    assert_eq!((found.only(), found.unsure.len()), (Ok(d("0.1")), 0));
}

// All is paid and the liability is 0, but the thing is still used, and is given back before the end: what is left of it is lost.
#[test]
fn given_back_after_everything_is_paid() {
    let mut what = lease_of(vec![1000_00, 1000_00, 0, 0], true, "0.05", 4);
    what.changes = vec![LeaseChange {
        period: 3,
        new: Some(New {
            cut: Some(Cut {
                asset: d("0"),
                liability: Kept::Share(d("0")),
            }),
            payments: vec![0],
            rate: d("0.05"),
            cost: Cost::Straight(1),
        }),
        paid: 0,
    }];
    let made = lease(&what).unwrap();
    let altered = &made.altered[0];
    // 1,000.00 + 1,000.00 / 1.05 = 1,952.38 over 4 years, of which 2 have gone.
    assert_eq!((altered.asset, altered.liability), (976_19, 0));
    assert_eq!((altered.asset_cut, altered.gain), (976_19, -976_19));
}
