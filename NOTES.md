# Notes

What was measured and compared. How to use it is in [README.md](README.md).

## How long it takes

One core of a laptop (Intel i5-12450H), optimised build, all steps of the results included, nothing else running. `cargo run --release --example speed` measures it again.

| | Time |
| --- | --- |
| A loan of 360 months, equal instalments; by days with ACT/ACT | 94 µs; 82 µs |
| The same with ten early repayments, the instalment found anew each time | 0.46 ms |
| 100,000 instalments, one each day | 33 ms |
| `irr` of 361 payments; `xirr`; yearly cost of the EU | 0.17 ms; 0.36 ms; 0.18 ms |
| `irr` of 40 payments with 26 changes of sign, all rates | 0.12 ms |
| An asset over 120 months; a lease of 120 months | 21 µs; 26 µs |
| `late` with 12 claims and 11 payments | 8 µs |
| 100,000 moves of stock, first in first out; moving average | 29 ms; 21 ms |

What takes long, at the limits or just below:

| | Time |
| --- | --- |
| `late` with 1,000 claims and 1,000 payments; the same with 100 rates | 22 ms; 0.14 s |
| `late` with 3,160 and 3,160, and 100 rates; with 3,170 `too_many` | 1.4 s; 1.5 s |
| 100,000 instalments, found anew 98 times | 1.1 s |
| A lease of 90,000 days, changed 108 times | 0.55 s |
| `irr` of 1,000 payments whose sign changes each time; of 100,000, `too_many` | 0.29 s; 0.69 s |
| `xirr` of 100,000 of them, `too_many` | 0.86 s |

All of the example together took 98 MB of memory at most.

It uses one core and starts no threads.

## Why numbers of its own

360 instalments with other decimal numbers in the same loop, all with the same result:

| | Time |
| --- | --- |
| rust_decimal 1.43 | 38–41 µs |
| This crate | 44–46 µs |
| fastnum 0.7 (128 bits) | 53–56 µs |
| decimal-rs | 75 µs |
| bigdecimal | 158 µs |
| dashu | 530 µs |

rust_decimal is a little faster, but has 28 digits, stops the program when a number does not fit, and makes 0 of 10⁻²⁰ × 10⁻²⁰ without a word. fastnum is as exact, with 118 places of `unsafe` code.

## Why not other libraries

| Looked at | Why not |
| --- | --- |
| QuantLib (C++, Python) | The most complete, made for trading: floating point numbers, no plans with pauses, early repayment and rounding to the cent, no depreciation, no leases |
| numpy-financial, pyxirr | The functions of spreadsheets, with floating point numbers; one rate of return even if there are several |
| rust_finprim 0.5 | Passed 7 of 21 plans, having only whole months, quarters and years, and 12 of 23 time value cases, having only whole numbers of periods |
| Apache Fineract, Frappe Lending, ERPNext | Whole systems with a database. Flat interest, loans paid out in parts, depreciation by days and moving due dates are here because they have them |
| jiff | Used, for the days |

## Rates of return

Between two places at which the payments are worth something, the search asks for bounds: how much can the worth change in between? If they show that it stays on one side of nought, there is no rate there; if they show that it only goes one way, there is one at most; else the stretch is halved. Signs are decided with floating point numbers and a bound for their error, and only where that is not enough with 38 digits. Work is counted, and a search that would go on ends with `too_many`.
