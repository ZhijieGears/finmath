# finmath

Financial calculations with fixed methods, for programs written in Rust: days and interest, loans, late payment, rates of return and the yearly cost of a loan, depreciation, leases, the cost of stock.

- **Every result comes with its steps**: which days, which rate, on what amount, the number before and after rounding.
- **You name the method and the rounding.** Where people do it differently there is no usual value to fall back on.
- **Exact decimal numbers**, 38 digits. What does not fit is an error, never a wrong number.
- **Every table adds up** to the last cent.

Everything is a plain function: no file is opened, no network, clock or random source is used, nothing is kept between calls. There is no `unsafe` code in this crate.

What it does **not** do: say which method a law, a contract or an accounting standard asks for; know rates, holidays or limits of any country; change currencies; book anything; taxes; options, curves, bond prices and other trading; decide whether a debt will be paid (loan classes, expected losses). Fees on single instalments are yours to add: they change neither interest nor principal.

```toml
[dependencies]
finmath = { git = "https://github.com/ZhijieGears/finmath", tag = "v0.1.0" }
jiff = "1.1" # for the days
```

| You want | Function |
| --- | --- |
| Days between two dates, due dates, days moved off holidays | [`count`], [`dates`], [`Calendar`] |
| Interest for some days; a rate quoted another way | [`accrue`], [`convert`] |
| A loan and its instalments | [`plan`] |
| Interest and fees for paying late, and what a payment is used for | [`late`] |
| What payments are worth, IRR, XIRR, MIRR, yearly cost (APR) | [`npv`], [`xnpv`], [`irr`], [`xirr`], [`mirr`] |
| PV, FV, PMT, NPER, RATE | [`Annuity`] |
| Depreciation | [`depreciate`], [`years`] |
| Leases as the lessee counts them; amortised cost with effective interest | [`lease`], [`amortise`] |
| Cost of what goes out of stock | [`stock`] |

## Amounts, numbers, rounding

An amount is an `i64` in the smallest unit of its currency: `1250` are 12.50 EUR. The currency itself is not needed here; do not mix them. Rates, quantities and what is not rounded yet are a [`Decimal`]: 4.5 % is `0.045`.

```rust
use finmath::{Decimal, Error, Way};

let rate: Decimal = "0.045".parse()?;                       // also Decimal::from(45) / Decimal::from(1000)
let interest = Decimal::from(1250_i64) * rate;              // 56.25 cents
assert_eq!(interest.money(Way::HalfUp.to(1))?, 56);         // an amount, rounded to the cent
assert_eq!(interest.money(Way::Up.to(5))?, 60);             // to five cents
assert_eq!(interest.round(Way::HalfEven.digits(1))?.to_string(), "56.2"); // a number, one digit behind the point
assert!(!(rate / Decimal::ZERO).good());                    // no number: shown as `?`, and `too_large` wherever it is used
# Ok::<(), Error>(())
```

A `Decimal` has 38 digits, of which 30 are sure after any reckoning: a number nearer than 10⁻³⁰ of itself to a middle or a whole one counts as being there, so 1/3 × 3 is 1.

- It reads `12`, `-0.045`, `1.5e-3`: up to 38 digits, exponents to 1000, digits on both sides of a point. It has `+ - * /`, `Decimal::ZERO`, `Decimal::ONE`, `From` for `i32`, `i64` and `u32`, and can be compared.
- It is shown without an exponent, up to 1000 noughts. `{:.2}` shows at least two digits behind the point and never rounds; width, alignment and `+` are as with other numbers.
- No number (`good()` is false) is neither equal to anything nor more or less, itself included, as with floats. So `Decimal`, and what has one in it, is `PartialEq` but not `Eq`.

| `Way` | 2.5 | -2.5 | 2.1 | -2.1 |
| --- | --- | --- | --- | --- |
| `HalfUp` | 3 | -3 | 2 | -2 |
| `HalfEven` | 2 | -2 | 2 | -2 |
| `HalfDown` | 2 | -2 | 2 | -2 |
| `Up` (away from 0) | 3 | -3 | 3 | -3 |
| `Down` (towards 0) | 2 | -2 | 2 | -2 |
| `Ceiling` | 3 | -2 | 3 | -2 |
| `Floor` | 2 | -3 | 2 | -3 |

`Way::to(n)` makes a `Rounding { way, to }` for amounts: to a multiple of `n` of the smallest unit. `Way::digits(n)` makes `Digits { way, digits }` for all else: so many behind the point, 20 at most.

Some tables ask for a `Carry`, because it changes the rows: `Rounded(Rounding)` goes on from what was booked in the row before; `Exact(Rounding)` goes on without rounding and rounds only what is shown, so rows that are alike may differ by one.

## Days

```rust
use finmath::{Calendar, DayCount, Error, Roll, Step, count, dates};
use jiff::civil::{Weekday, date};

let span = count(date(2003, 11, 1), date(2004, 5, 1), &DayCount::ActActIsda)?;
assert_eq!((span.days, span.over, span.under), (182, 66491, 133590)); // 61/365 + 121/366 years

let due = dates(date(2026, 1, 31), Step::Months { months: 1, day: 31 }, 3)?;
assert_eq!(due, [date(2026, 1, 31), date(2026, 2, 28), date(2026, 3, 31)]);

let calendar = Calendar::new(&[Weekday::Saturday, Weekday::Sunday], &[date(2026, 6, 1)], 252)?;
assert_eq!(calendar.roll(date(2026, 2, 28), Roll::Following)?, date(2026, 3, 2));
assert_eq!(calendar.roll(date(2026, 2, 28), Roll::ModifiedFollowing)?, date(2026, 2, 27)); // stays in its month
# Ok::<(), Error>(())
```

`count` returns a `Span`, three `i64`: `days` as counted, and `over` / `under`, the part of a year. Wherever a result says how long something was, it is a `Span`: `Piece::span`, `AmortisedRow::span`, `WorthStep::time` and `simple`, `By::part` (of a month there, with `days` 0).

| `DayCount` | Known as |
| --- | --- |
| `Act360`, `Act364`, `Act365`, `Act366`, `Act36525` | ACT/360, ACT/364, ACT/365 (Fixed), ACT/366, ACT/365.25 |
| `Act365L { yearly }` | ACT/365L: / 366 if the last day is in a leap year; with `yearly`, if there is a 29 February in it |
| `NoLeap` | NL/365: a 29 February does not count |
| `ActActIsda` | ACT/ACT ISDA: days in leap years / 366, the others / 365 |
| `ActActIcma { coupon: Date, months: u32, day: i8 }` | ACT/ACT ICMA: by periods of `months` through the day `coupon`, which has to be on `day` of the month (31: always the last) |
| `ActActAfb` | ACT/ACT AFB, "Euro": whole years back from the end, the rest / 366 if there is a 29 February in it |
| `Thirty360` | 30/360 ISDA, Bond Basis |
| `Thirty360Us` | 30/360 US, with the end of February; `YEARFRAC` with basis 0 |
| `Thirty360E` | 30E/360, Eurobond |
| `Thirty360EIsda { end }` | 30E/360 ISDA, German; `end` is the day everything ends |
| `Thirty360EPlus` | 30E+/360 |
| `Thirty365` | 30E/365: the days of `Thirty360E`, a 31st at both ends counting as the 30th |
| `Business(Calendar)` | Working days / the number the calendar was made with: BUS/252 |
| `Whole` | 1/1: a year, however long |
| `PerDay` | For rates that are for a day: 0.0005 is 0.05 % a day |

`Step` is `Days(u32)` or `Months { months: u32, day: i8 }`. `dates(first, step, count)` reckons each from the first; `first` has to be on `day`, or on the last of a shorter month.
`Calendar::new(days_of_rest, holidays, working_days_of_a_year)`; `works(day)` says whether it is a working day; `roll(day, Roll)` moves it: `Following`, `ModifiedFollowing`, `Preceding`, `ModifiedPreceding`.

## Interest

```rust
use finmath::{Balance, DayCount, Each, Error, Quote, Rate, Way, accrue, convert};
use jiff::civil::date;

let cent = Way::HalfUp.to(1);
let made = accrue(
    date(2023, 7, 1), date(2024, 7, 2),                     // the first day counts, the last does not
    &[Balance { from: date(2023, 7, 1), amount: 1356_00 }], // and what it is from another day on
    &[Rate { from: date(2023, 1, 1), rate: "0.040625".parse()? }],
    &DayCount::ActActIsda,
    &[],                                                    // days on which interest is added to the balance
    Each::Total(cent),
)?;
assert_eq!(made.interest, 55_31);
assert_eq!((made.pieces[0].span.days, made.pieces[1].span.days), (184, 183)); // here a leap year begins

// 12 % a year in twelve parts is 12.6825 % a year.
let yearly = convert("0.12".parse()?, Quote::Nominal(12), Quote::Effective, Way::HalfUp.digits(6))?;
assert_eq!(yearly.to_string(), "0.126825");
# Ok::<(), Error>(())
```

`Accrued { interest: i64, pieces: Vec<Piece>, added: Vec<Balance> }`; `added` is what was added to the balance and when.

| `Piece` | A stretch in which nothing changed; with `ActActIsda` every New Year begins another |
| --- | --- |
| `from`, `to: Date` | The first day, and the day after the last |
| `base: i64`, `rate: Decimal`, `span: Span` | Multiplied they are the interest |
| `interest: Decimal` | Not rounded, unless `Each` says so |

| `Each` | What is rounded |
| --- | --- |
| `Total(Rounding)` | All pieces together, once |
| `Piece(Rounding)` | Each piece |
| `Day(Digits, Rounding)` | The interest of one day, to digits of the smallest unit; then times the days, and the sum |

| `Quote` | 0.12 means |
| --- | --- |
| `Effective` | A year brings 12 %, interest on interest included |
| `Nominal(12)` | 1 % each month |
| `Periodic(12)` | 12 % each month |
| `Continuous` | Added at every moment |
| `Simple(years)`, `Discount(years)`: `Decimal` | Over so many years, without interest on interest; taken off at the start, as with bills |

## A loan

```rust
use finmath::{Adjust, Broken, Due, Error, Event, Extra, Instalment, Interest, Kind, Loan, Rate, Step, Way, plan};
use jiff::civil::date;

let cent = Way::HalfUp.to(1);
let mut loan = Loan {
    price: 12_000_00,
    down: 2_000_00,                                         // paid at once: 10,000.00 are lent
    start: date(2026, 1, 31),
    due: Due::Every { first: date(2026, 2, 28), step: Step::Months { months: 1, day: 31 }, count: 12 },
    rates: vec![Rate { from: date(2026, 1, 1), rate: "0.06".parse()? }],
    change: None,                                           // needed once there is a second rate
    interest: Interest::Periods { year: 12, broken: Broken::Share }, // each month 1/12 of the rate
    kind: Kind::Equal(Instalment::Exact),
    balloon: 0,
    pauses: vec![],
    events: vec![],
    round_interest: cent,
    round_instalment: cent,
};
let made = plan(&loan)?;
assert_eq!((made.levels[0].amount, made.levels[0].exact.to_string().starts_with("86066.4")), (860_66, true));
let row = &made.rows[1];
assert_eq!((row.opening, row.interest, row.principal, row.payment, row.closing), (9189_34, 45_95, 814_71, 860_66, 8374_63));
assert_eq!((made.rows[11].payment, made.rows[11].closing), (860_70, 0)); // the last one evens out the rounding
assert_eq!((made.interest, made.paid), (327_96, 10_327_96));

// A part repaid early: the instalment stays, there are fewer of them.
loan.events = vec![Event { date: date(2026, 5, 31), amount: Extra::Principal(3000_00), then: Adjust::Term }];
assert_eq!(plan(&loan)?.rows.iter().filter(|row| row.payment > 0).count(), 9 + 1);
# Ok::<(), Error>(())
```

| Field of `Loan` | |
| --- | --- |
| `price`, `down: i64` | What is bought or lent, and what is paid at once |
| `start: Date` | When it is paid out; interest runs from here |
| `due: Due` | `Every { first: Date, step: Step, count: usize }`, or `On(Vec<Date>)`: any days in order, for example moved by a calendar |
| `rates: Vec<Rate>` | The first from `start` or before |
| `change: Option<RateChange>` | `RateChange { when, then: Adjust }`. `When::Day`: a new rate counts from its day; `When::Next`: from the next period on |
| `interest: Interest`, `kind: Kind` | See below |
| `balloon: i64` | Principal left for the last instalment, on top of it |
| `pauses: Vec<Pause>` | `Pause { first, last: usize, interest: Paused }`: these instalments, counted from 1, repay nothing. `Paused::Paid`: interest is paid; `Added` to the principal; `Later`: waits without interest for the first instalment after; `Free`: there is none |
| `events: Vec<Event>` | `Event { date: Date, amount: Extra, then: Adjust }`. `Extra::Principal(n)`: so much principal, the interest up to that day is paid with the next instalment; `Payment(n)`: that interest first, then principal; `All`: all that is owed; `Lent(n)`: more is paid out |
| `round_interest`, `round_instalment` | `Rounding` of the interest of a row, and of the instalment |

| `Interest` | |
| --- | --- |
| `Periods { year: u32, broken: Broken }` | Every period is one of `year` equal ones. They have to be: 12 with steps of a month, 4 with three, 52 with 7 days; the days of `Due::On` about as far apart |
| `Days(DayCount)` | By the days of each |
| `Flat { year, broken, spread: Spread }` | On all that was lent, until the end, however much is repaid. `Spread::Even`, or `Digits` for the rule of 78. Only with one rate, no pause, no event but `Extra::All`, and `Equal(Exact)`, `EqualPrincipal` or `InterestOnly` |

| `Broken` | The first period, if it is longer or shorter than the others | A part of a period: a new rate or a repayment within |
| --- | --- | --- |
| `Whole` | A whole one all the same, with 18 days or with 49 | Its share of the days |
| `Share` | Its share of a whole one, back from the first instalment: 18/28 before the end of February. Not with `Due::On` | The same |
| `Days(DayCount)` | By its days; with `Due::On` always | By its days |

| `Kind` | Each time |
| --- | --- |
| `Equal(Instalment)` | The same amount. `Exact`: the one that repays all as the interest is really reckoned; `Standard { year }`: the usual formula, as if all periods were alike; `Given(n)`: this one |
| `EqualPrincipal` | The same principal, and its interest |
| `InterestOnly` | The interest; the principal at the end |
| `AtEnd { compound: bool }` | Nothing until the end; `compound`: interest is added to the principal at each date |
| `Own(Vec<Own>)` | As agreed: `Payment(n)`, `Principal(n)`, and `Rest` as the last |

| `Adjust` | After a new rate, a repayment, more lent; for `Equal` and `EqualPrincipal` |
| --- | --- |
| `Instalment` | Found anew, the end stays |
| `Term` | Stays; fewer or more of them |
| `Last` | Both stay; the last instalment takes the difference |

After a new rate the instalment of that period stays, and `then` counts from the next one on. After an event it counts for the instalment of that very period.

| `Plan` | |
| --- | --- |
| `first`, `lent: i64` | Lent on the first day; in all |
| `rows: Vec<LoanRow>` | |
| `levels: Vec<Level>` | Each time an instalment was found: `Level { number: usize, exact: Decimal, amount: i64 }` |
| `interest`, `paid: i64` | All of it |
| `flows(start)` | For [`xirr`]: what was lent below 0, on the first day and later, what is paid above. Add fees yourself |

| `LoanRow` | |
| --- | --- |
| `number: usize`, `date: Date`, `kind: RowKind` | Which instalment, from 1; `Instalment`, `Paused`, `Early`, `Lent` |
| `opening`, `closing: i64` | Principal: `closing = opening + added - principal` |
| `pieces: Vec<Piece>`, `exact: Decimal`, `interest: i64` | Of what the interest is made; before rounding; as booked |
| `payment`, `principal: i64` | What is paid, and what of it repays; below 0 for `Lent` |
| `added`, `waiting: i64` | Interest that went to the principal; that is still to be paid, and bears none |
| `accrued: i64` | At an event that did not pay it: interest of this period so far, which the next instalment pays |

- **Interest for odd days at the beginning** is shared by all instalments with `Exact` and left to the last one with `Standard`. If it is to be paid at once or on top of the first instalment, let the plan start one step before the first instalment, and get the days before that from [`accrue`].
- **Due dates moved by holidays:** give moved days in `Due::On` with `Interest::Days` if interest runs to the day it is paid; else make the plan with the usual days and move `date` in its rows with `Calendar::roll`.
- **Something new was agreed:** make a new plan from the last row that counts. What is owed then is `closing`, `waiting` and `accrued`: lend all three if the interest is to bear interest from now on, else lend `closing` and add the other two to its first payment.
- **Refused** as `bad_entry: events n`: `Principal(n)` or `Payment(n)` that repays more than is owed (take `All`), `Payment(n)` that does not cover the interest so far and what was waiting, and anything after all is repaid.
- A last instalment of very little, as `Term` may leave, is not put together with the one before.

## Paying late

```rust
use finmath::{Claim, DayCount, Error, Fee, Grace, LateRates, LateTerms, Order, Paid, Part, Way, late};
use jiff::civil::date;

let terms = LateTerms {
    rates: LateRates::ByDays(vec![(0, "0.09".parse()?)]),   // from so many days after the due date on
    days: DayCount::Act365,
    grace: Grace::FromDue(3),
    compound: vec![],
    limit: None,
    fee: Some(Fee::Amount(40_00)),
    parts: [Part::Costs, Part::Late, Part::Interest, Part::Principal], // what a payment is used for first
    order: Order::Oldest,
    rounding: Way::HalfUp.to(1),
};
// One instalment, two claims: `item` says that they belong together, so there is one fee.
let due = date(2026, 3, 10);
let claims = [
    Claim { item: 1, due, part: Part::Interest, amount: 50_00, bears: false },
    Claim { item: 1, due, part: Part::Principal, amount: 1000_00, bears: true },
];
let paid = Paid { date: date(2026, 4, 9), amount: 200_00 };
let out = late(&claims, &[paid], date(2026, 6, 8), &terms)?;

let used: Vec<_> = out.uses.iter().map(|one| (one.part, one.amount)).collect();
assert_eq!(used, [(Part::Costs, 40_00), (Part::Late, 7_40), (Part::Interest, 50_00), (Part::Principal, 102_60)]); // 30 days
let open = &out.claims[1];
assert_eq!((open.amount, open.late, open.charged), (897_40, 13_27, 20_67)); // 60 more
# Ok::<(), Error>(())
```

The due day does not count, the day of the payment and `until` do. A payment is used for what is due on its day; the rest is in `left` and not kept for later claims.

| `Claim` | |
| --- | --- |
| `item: usize` | A number of your own for the instalment or the invoice. Claims with the same one have one fee and one limit together; with different ones, one each |
| `due: Date` | The last day on which it is paid in time |
| `part: Part`, `amount: i64` | `Costs`, `Interest` or `Principal`; `Late` is only made here |
| `bears: bool` | Whether it bears interest when it is late |

| Field of `LateTerms` | |
| --- | --- |
| `rates: LateRates` | `ByDate(Vec<Rate>)`: by the calendar; `ByDays(Vec<(u32, Decimal)>)`: by how long it is late, the first from 0 |
| `days: DayCount` | `PerDay` for a rate for each day |
| `grace: Grace` | `FromDue(n)`: nothing within `n` days, later from the due date on, for what is not paid by then; `FromEnd(n)`: those days stay free |
| `compound: Vec<Date>` | Days on which open interest begins to bear interest; a payment is used for interest that bears none first |
| `limit: Option<Limit>` | The most interest for an item: `Share(0.05)` of it, or `Amount(n)`. The fee is not in it. If two claims want more than is left, each gets its share |
| `fee: Option<Fee>` | Once for each item, with its first claim that is late: `Amount(n)`, `Share(part)`, `More(n, part)` or `Less(n, part)` of both |
| `parts: [Part; 4]`, `order: Order` | `Order::Oldest`: all parts of the oldest item, then the next; `Order::Parts`: the first part of all claims, then the next |
| `rounding: Rounding` | For the interest of a claim, all of it up to a day together |

A `Share` is one of all that was claimed for the item in the beginning, paid in the meantime or not.

| `Late` | |
| --- | --- |
| `claims: Vec<Open>` | For each claim what is left: `amount` of itself, `fee`, `late` of the interest; `charged`: all that interest, paid or not (`i64`); `exact: Decimal`: before rounding and limit; `pieces: Vec<Piece>` |
| `uses: Vec<Use>` | `Use { payment, claim: usize, part: Part, amount: i64 }`, the places from 0 |
| `left: Vec<i64>` | Of each payment |

## What payments are worth, and at which rate

```rust
use finmath::{Annuity, DayCount, Decimal, Error, Flow, Time, Unit, Way, irr, npv, xirr};
use jiff::civil::date;

let four = Way::HalfUp.digits(4);
let flows = [Flow { date: date(1994, 1, 1), amount: -1000_00 }, Flow { date: date(1995, 7, 1), amount: 1200_00 }];
assert_eq!(xirr(&flows, &Time::Eu(Unit::Months { months: 1, day: 1 }), four)?.only()?.to_string(), "0.1292"); // 18 months
assert_eq!(xirr(&flows, &Time::Eu(Unit::Years { day: 1 }), four)?.only()?.to_string(), "0.1296");     // a year and 181 days

// Two rates make this nought. None is hidden, and `only` refuses to choose.
let two = irr(&[-100, 230, -132], four)?;
assert_eq!((two.rates[0].to_string(), two.rates[1].to_string()), ("0.1".into(), "0.2".into()));
assert_eq!(two.only(), Err(Error::SeveralRates));
assert_eq!(two.near("0.12".parse()?)?.to_string(), "0.1");                     // the nearest to an estimate

// 200 a month for 48 months repay 8000: 0.77 % a month.
let loan = Annuity { rate: Decimal::ZERO, count: 48.into(), payment: -200_00, present: 8000_00, future: 0, first: false };
assert_eq!(loan.rate(four)?.only()?.to_string(), "0.0077");
assert_eq!(npv(&[-1000_00, 1100_00], "0.1".parse()?, Way::HalfUp.to(1))?.amount, 0);
# Ok::<(), Error>(())
```

- `npv(amounts, rate, Rounding)` and `irr(amounts, Digits)`: one payment each period, the **first one now** (`NPV` of spreadsheets has it one period away: put a 0 in front). `mirr(amounts, borrowed, put_away, Digits)`: two rates of your own.
- `xnpv(flows, &Time, rate, Rounding)` and `xirr(flows, &Time, Digits)`: `Flow { date, amount }` in any order.
- `Worth { exact: Decimal, amount: i64, steps: Vec<WorthStep> }`, a step for each payment: `amount: i64`; `time: Span`, the periods, years or whole unit-periods to it; `simple: Span`, the part of a unit-period with simple interest, only with `Time::Us`; `factor: Decimal`, what 1 is worth; `worth: Decimal`.
- `Rates { rates: Vec<Decimal>, unsure: Vec<(Decimal, Decimal)> }`: every rate between -99.99 % and 1,000,000 %. This is proved, not tried: where it cannot be told whether the payments reach nought or only come near it, the stretch is in `unsure`.
- `only()` is the rate, `no_rate` or `several_rates`. `near(estimate)` is the one nearest to an estimate, such as the rate of the contract, and `several_rates` only if two are as near.
- `Annuity { rate, count: Decimal, payment, present, future: i64, first: bool }`: the methods `future`, `present`, `payment`, `count` and `rate` find each from the other fields, with the signs of spreadsheets. `rate` is for one period; `first`: payments at its beginning. `rate()` needs a whole `count`; `count()` may be broken, and below 0 if the signs do not fit, as `NPER`.

| `Time` | Rate |
| --- | --- |
| `Days(DayCount)` | A year, effective. With `Act365` it is `XIRR` |
| `Eu(Unit)` | Yearly cost of a credit by the formula of the directives 2008/48/EC and (EU) 2023/2225: whole weeks, months or years back from each payment; then days / 366 if there is a 29 February in the year that ends where these begin, else / 365. `Weeks(1)`, `Months { months: 1, day }` or `Years { day }` |
| `Us(Unit)` | Annual percentage rate by the actuarial method of Regulation Z, appendix J: whole unit-periods back from each payment, simple interest for the part that is left. `Days`, `Weeks(n)`, `HalfMonths { day }`, `Months { months: u32, day: i8 }` to 11, `Years { day }` |

**`day` is the day of the month payments were agreed for**, as in `Step`: 30 for the 30th, 31 for the last of each month. It matters on the last of a short month, whose date does not say it: 28 February is one month after 28, 30 or 31 January. A payment on any other day than that or the last of a month is counted by the day it is on. With payments on different days (a loan paid out on the 10th, instalments on the 30th) it is that of the instalments.

Two things of appendix J are left to you. A loan of less than a year that is repaid at once has that time as its unit-period, (b)(5)(vi): take `irr` × 365 / days. And if payments come before all is lent, as in its student loan (c)(7)(ii), two rates may fit: 32.04 % and 922 % there. Neither the text nor the official commentary says which one counts; it finds the rate by iteration from an estimate, (b)(9), and prints 32.04 %, which `near` gives for any usual estimate.

For a yearly rate from a monthly one, as other countries define it, use `irr` and then `convert` from `Quote::Periodic(12)`. Which costs belong to the payments is for you to say.

## Depreciation

```rust
use finmath::{Asset, Carry, Decimal, Error, First, Last, Method, Pace, Sale, Then, Way, depreciate, years};
use jiff::civil::date;

let mut asset = Asset {
    cost: 50_000_00,
    residual: 2_000_00,
    start: date(2026, 1, 1),
    method: Method::Declining { months: 60, factor: Decimal::from(2), pace: Pace::YearOfUse, then: Then::Months(24) },
    first: First::Same,
    changes: vec![],
    sale: None,
    carry: Carry::Exact(Way::HalfUp.to(1)),                 // `Rounded` has 1,666.67 each month: 20,000.04 a year
};
let made = depreciate(&asset)?;
let by_year: Vec<i64> = years(&made.rows, 1)?.iter().map(|year| year.amount).collect(); // business years from January
assert_eq!(by_year, [20_000_00, 12_000_00, 7_200_00, 4_400_00, 4_400_00]);

asset.sale = Some(Sale { date: date(2027, 1, 5), price: 31_000_00, last: Last::None });
let sold = depreciate(&asset)?.sold.unwrap();
assert_eq!((sold.book, sold.gain), (30_000_00, 1_000_00));
# Ok::<(), Error>(())
```

| `Method` | |
| --- | --- |
| `Straight { months: u32 }` | The same each month |
| `Days { months: u32 }` | The same each day |
| `Use { total: Decimal, used: Vec<Decimal> }` | By what it did in each month: kilometres, hours, pieces |
| `Declining { months: u32, factor: Decimal, pace: Pace, then: Then }` | Each year `factor` × 12 / `months` of the book value; 2 is double declining. For a fixed rate a year take rate × years as `factor` |
| `Digits { years: u32, rising: bool }` | Sum of the years' digits: 4/10, 3/10, 2/10, 1/10, or `rising` |

`Pace`: the book value is looked at anew each `YearOfUse`, at each `BusinessYear(first_month)`, or each `Month`. `Then`: `Straight` from the first of these times on at which that is more; straight for the last `Months(n)`, from the very month they begin with; `Rest` in the last stretch; what is left `Stays`.

| `First` | It begins |
| --- | --- |
| `Same`, `Next`, `UpTo(day)` | With the month of `start`; the month after; the same one if it is not later than `day` |
| `Days`, `Half` | With the days left of the month, that of `start` included; with half of it |
| `MiddleOfYear(m)`, `MiddleOfQuarter(m)` | As if put to use in the middle of the business year with first month `m`, or of its quarter |

`changes: Vec<Change>`, `Change { month: Date, what: What }`, count from the beginning of a month; what was depreciated stays as it is. `What::Life { months: u32, residual: i64 }`: from now on; `Total { total, residual }`: the same for `Use`; `Value(n)`: the book value is now `n`, impaired or written up; `Added(n)`: more cost. `sale: Option<Sale>`, `Sale { date: Date, price: i64, last: Last }`: of its month `Last::Whole`, `None`, `Days` (that of the sale included) or `Half` counts.

| `AssetPlan` | |
| --- | --- |
| `rows: Vec<AssetRow>` | Each month: `month: Date`, its first day; `change: i64` at its beginning; `parts: Vec<By>`; `exact: Decimal`, the sum of them; `amount`, `total`, `book: i64`: lost in it, so far, and left |
| `By` | `part: Span` of the month × `month: Decimal`, what a whole one loses from `base: Decimal`, is `lost: Decimal`, but no more than is left above `residual` |
| `sold: Option<Sold>` | `Sold { book, gain: i64 }` |

`years(rows, first_month)` adds them up: `AssetYear { from: Date, change, amount, total, book: i64 }`.

The methods of Japan that go down by 200 % have rates printed with three digits and are rounded to the yen once a year. `Declining` takes `factor` / `months` as it is and rounds each month: a table that has to agree with theirs to the yen is not made here.

Prepaid costs and deferred income are spread the same way: `cost` is the amount, `residual` 0, the method `Straight`, or `Days` with `First::Days`.

## Leases and amortised cost

```rust
use finmath::{Amortise, Carry, Compound, Cost, Error, Flow, Lease, LeaseChange, Step, Way, amortise, lease};
use jiff::civil::date;

let whole = Way::HalfUp.to(1);
// The first example of IFRS 16 with numbers: ten years, 50,000 at the beginning of each, 5 %.
let mut office = Lease {
    start: date(2026, 1, 1),
    step: Step::Months { months: 12, day: 1 },
    payments: vec![50_000; 10],
    advance: true,
    rate: "0.05".parse()?,
    compound: Compound::Effective(1),
    prepaid: 0,
    costs: 20_000,
    restoring: 0,
    incentives: 5_000,
    cost: Cost::Straight(10),
    changes: vec![],
    carry: Carry::Exact(whole),
};
let made = lease(&office)?;
assert_eq!((made.first, made.liability, made.asset), (50_000, 355_391, 420_391));
assert_eq!((made.rows[0].interest, made.rows[0].closing, made.rows[0].depreciation), (17_770, 373_161, 42_039));

office.changes = vec![LeaseChange { period: 3, new: None, paid: 0 }];       // it ends after two years
let end = lease(&office)?.altered[0];
assert_eq!(end.gain, end.liability - end.asset);

// A bond bought for 1000 that pays 59 a year and 1250 at the end: 10 %.
let flows = (2027..=2031).map(|year| Flow { date: date(year, 1, 1), amount: if year == 2031 { 1309 } else { 59 } });
let bond = Amortise {
    start: date(2026, 1, 1), amount: 1000, flows: flows.collect(),
    rate: None, compound: Compound::Effective(1), carry: Carry::Exact(whole),
};
let made = amortise(&bond)?;
assert_eq!((made.rate.round(Way::HalfUp.digits(3))?.to_string(), made.rows[0].interest), ("0.1".into(), 100));
# Ok::<(), Error>(())
```

| Field of `Lease` | |
| --- | --- |
| `start: Date`, `step: Step` | The periods of the table; they go through `start`, so `day` is that of `start`, or 31 for the last of a month |
| `payments: Vec<i64>` | One for each period, 0 where nothing is paid; what is guaranteed or paid to buy it goes into the last |
| `advance: bool` | Paid at the beginning of its period: the first one is then paid at once and no part of the liability |
| `rate: Decimal`, `compound: Compound` | `Nominal(12)`: rate / 12 a month; `Effective(12)`: the 12th root of 1 + rate; `Days(DayCount)`: 1 + rate to the power of the part of a year. Their number has to go with `step`: 12 with a month, 1 with 12 months |
| `prepaid`, `costs`, `restoring`, `incentives: i64` | Make the right of use more, the last one less. `restoring` at its present value; the debt for it is not in the table |
| `cost: Cost` | `Straight(periods)`: the right of use goes down evenly (IFRS 16, CAS 21, finance leases of ASC 842); `Even`: interest and depreciation together are the same each period (operating leases of ASC 842) |
| `changes: Vec<LeaseChange>` | `LeaseChange { period: usize, new: Option<New>, paid: i64 }`, at the beginning of a period, 2 at least. `new: None` ends the lease. `New { cut, payments: Vec<i64>, rate: Decimal, cost: Cost }`: from here on. `cut: Option<Cut>` if something is given back: `Cut { asset: Decimal, liability: Kept }`, the part of the right of use that is kept, and `Kept::Share(part)` or `Kept::Payments(payments)` of the liability at the old rate |
| `carry: Carry` | |

| `LeasePlan` | |
| --- | --- |
| `first`, `liability`, `asset: i64`, `exact: Decimal` | Paid on the first day; owed after that, and the same before rounding; the right of use |
| `rows: Vec<LeaseRow>` | `from`, `to: Date`; the liability: `opening`, `payment`, `exact: Decimal`, `interest`, `closing`; `depreciation`, and what is left of the `asset` |
| `altered: Vec<Altered>` | For each change: `period: usize`; `liability` and `asset` before it; `liability_cut`, `asset_cut`: gone with what was given back; `adjusted`: by how much the liability became more; `to_asset`: how much of that went to the right of use, all unless that would fall below 0; `gain` at once |

`Amortise`: `amount: i64` is above 0 for a claim and for a debt, `flows: Vec<Flow>` what comes back or is paid, in order. `rate: Option<Decimal>`; `None` finds the effective rate, which is also the implicit rate of a lease for the lessor. With `Nominal(n)` and `Effective(n)` the flows have to be about one of `n` periods of a year apart, up to 10 days more or less, and each counts as one; for other days take `Compound::Days`.

`Amortised { rate: Decimal, rows: Vec<AmortisedRow>, left: i64 }`, a row `{ date: Date, opening: i64, span: Span, exact: Decimal, interest, flow, closing: i64 }`. `left` is what the last row ends with: 0 if the rate was found. With a rate you gave, it says how far that rate and the flows are from belonging together.

## Cost of stock

```rust
use finmath::{Error, Layer, Move, StockMethod, Way, stock};

let there = [Layer { quantity: "300".parse()?, cost: 3000_00 }];
let moves = [Move::In(Layer { quantity: "200".parse()?, cost: 3000_00 }), Move::Out("400".parse()?)];
let made = stock(&there, &moves, StockMethod::First, Way::HalfUp.to(1))?;
assert_eq!((made.rows[1].cost, made.rows[1].value), (4500_00, 1500_00)); // 300 at 10.00 and 100 at 15.00
assert_eq!(made.rows[1].taken.len(), 2);
# Ok::<(), Error>(())
```

`StockMethod`: `First` in, first out; `Last` in, first out; `Moving { unit }`: the average at that moment; `Period { unit }`: the average of what was there and all that came in, for the moves of one period. `unit: Option<Digits>` rounds the cost of one first.
| `Stock` | |
| --- | --- |
| `rows: Vec<StockRow>` | For each `Move`: `cost: i64` of what came or went; `quantity: Decimal` and `value: i64` left after it (with `Period` that quantity at the average of the whole period); `taken: Vec<Taken>` |
| `Taken` | `from: Option<usize>`: the place of the layer, first `opening`, then `moves`; `quantity`, `unit`, `exact: Decimal`; `cost: i64` |
| `left: Vec<Layer>` | The `opening` of the next call |

The cent left over by rounding goes out with the last piece. Stock never goes below 0: more than there is on the day it goes out is `not_enough`, with `Period` too, so put a missing receipt in first. What a customer returns is an `In` at the cost it went out with; what goes back to a supplier is an `Out` and has the cost of the method, the difference to what the supplier pays is yours to book. `Out(0)` costs nothing.

## If you come from a spreadsheet

| There | Here |
| --- | --- |
| `PMT`, `PV`, `FV`, `NPER`, `RATE`; `RRI`, `PDURATION` | [`Annuity`]; the last two with `payment` 0 |
| `IPMT`, `PPMT`, `CUMIPMT`, `CUMPRINC` | Rows of [`plan`], rounded as they are booked |
| `NPV`, `IRR`, `XNPV`, `XIRR`, `MIRR` | [`npv`] with a 0 in front, [`irr`], [`xnpv`], [`xirr`], [`mirr`] |
| `EFFECT`, `NOMINAL`, `DISC`, `INTRATE` | [`convert`] |
| `SLN`, `SYD` | [`depreciate`] with `Straight`, `Digits` |
| `DDB`, `VDB` | `Declining` with `Pace::YearOfUse` and `Then::Stays`, `Then::Straight` |
| `DB` | The rate from `Annuity::rate`, `Declining` with rate × years, `Pace::BusinessYear`, `Then::Stays` |
| `YEARFRAC` | [`count`]; basis 0, 2, 3, 4 are `Thirty360Us`, `Act360`, `Act365`, `Thirty360E`. Basis 1 is not here |
| `ACCRINT`, `FVSCHEDULE` | [`accrue`] |

`DISC`, `INTRATE`, `ACCRINT` and `FVSCHEDULE` were matched by what they are said to do, not by comparing results.

Not here: `AMORDEGRC`, `DAYS360` (it treats the end of February in its own way), `DOLLARDE`, days of coupons, prices, yields and durations of bonds.

## Errors

`Error::code()` never changes once published; `to_string()` adds which field, and in lists the place **from 0**.

| Code | Variant | When | What to do |
| --- | --- | --- | --- |
| `bad_number` | `BadNumber` | A text that is no decimal number, or has more than 38 digits | Ask again |
| `bad_input` | `BadInput(field)` | A value that cannot be, or does not go with the others, such as steps of a year with a rate for months | Fix the call |
| `bad_entry` | `BadEntry(list, place)` | The same in a list: not in order, below 0, after the end, further apart than the periods of the rate | Fix the entry |
| `too_many` | `TooMany(what)` | More than 100,000 (`MAX`) in a list or a table, or more than 10,000,000 (`MAX_STEPS`) steps | Cut it into parts |
| `too_large` | `TooLarge` | An amount above 9.2 × 10¹⁸, a number that is none, a day after the year 9999 | Look for the mistake in what was put in |
| `not_repaid` | `NotRepaid(instalment)`, from 1 | The instalment does not even cover the interest, or `Due::On` has no day left | A larger instalment, more days |
| `no_rate` | `NoRate` | No rate makes the payments nought | Look at the signs |
| `several_rates` | `SeveralRates` | More than one does, or it cannot be told | `near` an estimate, show all in `Rates`, or use `mirr` |
| `not_enough` | `NotEnough(place)` | More goes out of stock than is there | Look for a missing receipt |

Rates below 0 are taken where they have a meaning (interest, rates of return, leases), not for loans and late payment.

## Limits

A list or a table has 100,000 entries at most (`MAX`), and a call 10,000,000 steps (`MAX_STEPS`): what would take longer ends with `too_many`.

| On one core of a laptop | Time |
| --- | --- |
| A loan of 360 months; its yearly rate | 0.1 ms; 0.2 to 0.4 ms |
| 100,000 instalments; 100,000 moves of stock | 34 ms; 30 ms |
| `irr` or `xirr` of 1,000 payments whose sign changes each time | 0.3 s |
| **The slowest found**: `late` with 3,160 claims, as many payments and 100 rates | 1.5 s |
| 100,000 instalments found anew 98 times | 1.1 s |

Do the late payments of each customer by themselves: the work is claims times payments. More measurements, and what was compared before it was made this way, are in [NOTES.md](https://github.com/ZhijieGears/finmath/blob/main/NOTES.md).

## What was checked, and with what

| | Against |
| --- | --- |
| Numbers | Python's `decimal`: 600,000 sums, differences, products and quotients, all equal to the last of 38 digits; 1,000 roundings |
| Days | QuantLib 1.44 (14 conventions, 135 pairs each, the end of February among them); the others and ISDA 1998, SIX by their own words and examples |
| Interest, late payment | 300 cases reckoned day by day with fractions; examples of gov.uk and the Spanish tax agency |
| Loans | Reckoned with fractions by another program: 900 plans of chance with all kinds, first periods, pauses, rates and events; examples of the People's Bank of China |
| Rates of return | Roots of the polynomials with 60 digits (300), pyxirr 0.10, numpy-financial 1.1, Microsoft's examples |
| Yearly cost, EU | Annex III of Directive 98/7/EC; the examples for time in the guidelines of the Commission, SWD(2012) 128, 4.1.1 |
| Yearly cost, US | All 20 examples of appendix J of Regulation Z (12 CFR 1026, 2024), taken from the official text: 18 give the printed rate at once, (c)(5)(i) and (c)(7)(ii) as said above |
| Depreciation | 600 assets reckoned with fractions; tables A-1 and A-2 of IRS publication 946, Microsoft's examples |
| Leases, amortised cost | IFRS 16 examples 13, 14, 16 to 19; IFRS 9 B.26, B.27; HMRC CFM21650; 300 leases, the liability found from the end instead of row by row |
| Stock | A textbook example; 200 lists by chance |
| 19 functions of spreadsheets | LibreOffice, 1,320 calls: equal, but for 5 rates it does not find and 6 it gives though there is none |
| Whatever is put in | 200,000 rounds through every function with impossible dates, amounts at both ends of what fits and numbers that are none: an answer or an error each time, and every answer can be shown |
| All of it, from this page alone | Somebody who did not write it, with programs of their own: tens of thousands of cases. What they found is mended, and a test each |

The examples of IFRS round between the steps, so some of their numbers differ by one from what is here.

**What was not:** used in a real business, or read by an accountant; ASC 842 and CAS 21 against official examples (operating leases only against the fractions); `Us` with `Days`, `Eu` with `Weeks(1)` against official examples; a change to straight depreciation within a year of use against a published table (none was found: checked by hand and against the fractions); `Act364`, `Act366`, `PerDay` in a real contract; other machines than x86-64 Linux.

**What an expert has to say for your case:** which day count, rounding and order of payments the contract or law has; which costs belong into the yearly cost of a loan; whether interest on interest, the rule of 78 or a penalty is allowed, and its limits; which depreciation method, first month and life are allowed for the books and for taxes; the discount rate, the lease term and whether a change of a lease is a new lease; whether last in first out is allowed (IFRS does not).

## Licence

Apache-2.0.
