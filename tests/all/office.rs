//! The functions of LibreOffice, asked with a sheet of our own by `tests/files/office.py`: how each of them is had here.

use finmath::*;

use crate::{CENT, d, day, loan};

fn f(number: Decimal) -> f64 {
    number.to_string().parse().unwrap()
}

#[test]
fn functions_of_libreoffice() {
    let fine = Way::HalfEven.digits(16);
    for line in include_str!("../files/office.txt").lines() {
        let (asked, shown) = line.split_once(" = ").unwrap();
        let part: Vec<&str> = asked.split(' ').collect();
        let i = |at: usize| part[at].parse::<i64>().unwrap();
        let list = |at: usize| -> Vec<i64> {
            let inside = part[at].trim_matches(['{', '}']);
            inside.split('|').map(|one| one.parse().unwrap()).collect()
        };
        let annuity = |rate, count, payment, present, future, first: &str| Annuity {
            rate,
            count,
            payment,
            present,
            future,
            first: first == "1",
        };
        let nought = d("0");
        // Of an asset the loss of one year.
        let year = |method, start: &str, year: i64, residual| {
            let made = depreciate(&Asset {
                cost: i(1),
                residual,
                start: day(start),
                method,
                first: First::Same,
                changes: vec![],
                sale: None,
                carry: Carry::Exact(CENT),
            });
            let years = years(&made.unwrap().rows, 1).unwrap();
            years.get(year as usize - 1).map_or(0, |year| year.amount) as f64
        };
        let declining = |factor, pace, then| Method::Declining {
            months: part[3].parse::<u32>().unwrap() * 12,
            factor,
            pace,
            then,
        };
        if part[0] == "RATE" && part[1] == "1" && part[5] == "1" {
            // Both amounts on the same day: no rate at all, where the sheet has -100 %.
            let rates = annuity(nought, d("1"), i(2), i(3), i(4), "1").rate(fine);
            assert_eq!(rates.unwrap().only(), Err(Error::NoRate));
            continue;
        }
        // What comes out, and how far it may be from what is shown: a half where it is a rounded amount.
        let (ours, near) = match part[0] {
            "PMT" => (
                annuity(d(part[1]), d(part[2]), 0, i(3), i(4), part[5])
                    .payment(CENT)
                    .unwrap() as f64,
                0.5,
            ),
            "FV" => match annuity(d(part[1]), d(part[2]), i(3), i(4), 0, part[5]).future(CENT) {
                Ok(amount) => (amount as f64, 0.5),
                Err(error) => panic!("{line}: {error}"),
            },
            "PV" => (
                annuity(d(part[1]), d(part[2]), i(3), 0, i(4), part[5])
                    .present(CENT)
                    .unwrap() as f64,
                0.5,
            ),
            "NPER" => (
                f(annuity(d(part[1]), nought, i(2), i(3), i(4), part[5])
                    .count(fine)
                    .unwrap()),
                0.0,
            ),
            "RATE" => (
                f(annuity(nought, d(part[1]), i(2), i(3), i(4), part[5])
                    .rate(fine)
                    .unwrap()
                    .only()
                    .unwrap()),
                0.0,
            ),
            "RRI" => (
                f(annuity(nought, d(part[1]), 0, -i(2), i(3), "0")
                    .rate(fine)
                    .unwrap()
                    .only()
                    .unwrap()),
                0.0,
            ),
            "PDURATION" => (
                f(annuity(d(part[1]), nought, 0, -i(2), i(3), "0")
                    .count(fine)
                    .unwrap()),
                0.0,
            ),
            "EFFECT" => (
                f(convert(
                    d(part[1]),
                    Quote::Nominal(i(2) as u32),
                    Quote::Effective,
                    fine,
                )
                .unwrap()),
                0.0,
            ),
            "NOMINAL" => (
                f(convert(
                    d(part[1]),
                    Quote::Effective,
                    Quote::Nominal(i(2) as u32),
                    fine,
                )
                .unwrap()),
                0.0,
            ),
            "CUMIPMT" => {
                let made = plan(&loan(i(3), "2026-01-01", "2026-02-01", 60, "0.12")).unwrap();
                let upto = i(5) as usize;
                let interest: i64 = made.rows[..upto].iter().map(|row| row.interest).sum();
                (-interest as f64, upto as f64) // each row is rounded
            }
            "NPV" => {
                // The first of them is one period away.
                let mut flows = vec![0];
                flows.extend((2..part.len()).map(i));
                (npv(&flows, d(part[1]), CENT).unwrap().amount as f64, 0.5)
            }
            "IRR" => (f(irr(&list(1), fine).unwrap().only().unwrap()), 0.0),
            "MIRR" => (
                f(mirr(&list(1), d(part[2]), d(part[3]), fine).unwrap()),
                0.0,
            ),
            "SLN" => (
                year(
                    Method::Straight {
                        months: 12 * i(3) as u32,
                    },
                    "2026-01-01",
                    1,
                    i(2),
                ),
                0.5,
            ),
            "SYD" => {
                let method = Method::Digits {
                    years: i(3) as u32,
                    rising: false,
                };
                (year(method, "2026-01-01", i(4), i(2)), 1.0) // a difference of two rounded amounts
            }
            "DDB" => (
                year(
                    declining(d(part[5]), Pace::YearOfUse, Then::Stays),
                    "2026-01-01",
                    i(4),
                    i(2),
                ),
                1.0,
            ),
            "VDB" => (
                year(
                    declining(d(part[6]), Pace::YearOfUse, Then::Straight),
                    "2026-01-01",
                    i(5),
                    i(2),
                ),
                1.0,
            ),
            "DB" => {
                // The rate that leads to what is left, to three digits.
                let rate =
                    annuity(nought, d(part[3]), 0, -i(1), i(2), "0").rate(Way::HalfUp.digits(3));
                let factor = -rate.unwrap().only().unwrap() * d(part[3]);
                let start = format!("2026-{:02}-01", 13 - i(5));
                (
                    year(
                        declining(factor, Pace::BusinessYear(1), Then::Stays),
                        &start,
                        i(4),
                        0,
                    ),
                    1.0,
                )
            }
            "YEARFRAC" => {
                let how = match part[3] {
                    "0" => DayCount::Thirty360Us,
                    "2" => DayCount::Act360,
                    "3" => DayCount::Act365,
                    _ => DayCount::Thirty360E,
                };
                let span = count(day(part[1]), day(part[2]), &how).unwrap();
                (span.over as f64 / span.under as f64, 0.0)
            }
            name => panic!("{name}"),
        };
        if shown == "Err:523" {
            // It does not find some that are far below nought, though there is just one: -b / a - 1.
            let [a, b] = list(1)[..] else {
                panic!("{line}")
            };
            assert!(
                (ours - (-b as f64 / a as f64 - 1.0)).abs() < 1e-12,
                "{line}: {ours}"
            );
            continue;
        }
        let shown: f64 = shown.parse().unwrap_or_else(|_| panic!("{line}"));
        let digits = if near == 0.0 { 1e-11 } else { 2e-13 };
        assert!(
            (ours - shown).abs() <= near + 1e-9 + digits * shown.abs(),
            "{line}: {ours}"
        );
    }
}
