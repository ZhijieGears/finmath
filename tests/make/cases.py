"""Writes tests/cases/*.json: every case's expected result comes from the reference implementation (reference.py
and ops_*.py, Python's decimal module), and each case that reproduces a published example asserts the published
figures, so the reference itself is checked. Run from the repository root: python -I tests/make/cases.py"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ops_assets  # noqa: E402
import ops_loans  # noqa: E402
import ops_rates  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "cases")


def write(operation, note, run, cases):
    out = []
    for c in cases:
        params, value, cnote = c["params"], c["value"], c.get("note")
        res = run(params, value)
        for path, want in c.get("check", {}).items():
            got = res
            for k in path.split("."):
                got = got[int(k)] if isinstance(got, list) else got[k]
            if got != want:
                raise SystemExit(f"{operation} {cnote}: {path} = {got}, the published figure is {want}")
        case = {"params": params, "value": value, **res}
        if cnote:
            case["note"] = cnote
        out.append(case)
    name = "".join("-" + ch.lower() if ch.isupper() else ch for ch in operation)
    with open(os.path.join(OUT, name + ".json"), "w", encoding="utf-8") as f:
        json.dump({"operation": operation, "note": note, "cases": out}, f, indent=1, sort_keys=True, ensure_ascii=False)
        f.write("\n")



def yf(conv, start, end, note=None, check=None, **extra):
    c = {"params": {"convention": conv}, "value": {"start": start, "end": end, **extra}}
    if note:
        c["note"] = note
    if check:
        c["check"] = check
    return c


ISDA_1998 = "ISDA, EMU and Market Conventions: Recent Developments (1998), section 4, example"
year_fraction_cases = [
    yf("act_act_isda", "2003-11-01", "2004-05-01", ISDA_1998 + " 1: 61/365 + 121/366 = 0.497724380567",
       {"days": 182}),
    yf("act_act_icma", "2003-11-01", "2004-05-01", ISDA_1998 + " 1, ICMA: 182 / (2 × 182) = 0.5",
       {"year_fraction": "0.5"}, frequency="semiannual", reference_start="2003-11-01", reference_end="2004-05-01"),
    yf("act_act_afb", "2003-11-01", "2004-05-01", ISDA_1998 + " 1, AFB: 182/366 = 0.497267759563"),
    yf("act_act_isda", "1999-02-01", "1999-07-01", ISDA_1998 + " 2 (short first period): 150/365",
       {"year_fraction": "0.4109589041095890410958904109589041"}),
    yf("act_act_icma", "1999-02-01", "1999-07-01", ISDA_1998 + " 2, ICMA with the notional period 1998-07-01 to 1999-07-01: 150/365",
       {"year_fraction": "0.4109589041095890410958904109589041"}, frequency="annual", reference_start="1998-07-01", reference_end="1999-07-01"),
    yf("act_act_afb", "1999-02-01", "1999-07-01", ISDA_1998 + " 2, AFB: 150/365"),
    yf("act_act_isda", "2002-08-15", "2003-07-15", ISDA_1998 + " 3 (long first period, first part): 334/365"),
    yf("act_act_isda", "1999-12-31", "2000-12-31", "a whole leap year across two calendar years: 1/365 + 365/366"),
    yf("act_act_isda", "2004-01-01", "2008-01-01", "four whole years, one of them leap"),
    yf("act_act_afb", "1994-02-10", "1997-06-30", "AFB over three years: whole years back from 1997-06-30, then 140/365"),
    yf("act_act_afb", "2000-02-28", "2004-02-28", "AFB counting back from 28 February in a leap year lands on 29 February"),
    yf("act_360", "2026-01-15", "2026-07-15", "人民币利率管理规定 article 20: 年利率 ÷ 360; 181 days"),
    yf("act_360", "2026-03-01", "2026-03-01", "an empty period"),
    yf("act_365_fixed", "2024-01-01", "2025-01-01", "a leap year still counts 366/365"),
    yf("act_365_l", "2024-01-01", "2025-01-01", "ICMA rule 251.1(i), annual: the period contains 29 February", frequency="annual"),
    yf("act_365_l", "2024-03-01", "2025-03-01", "annual, no 29 February in the period", frequency="annual"),
    yf("act_365_l", "2023-08-15", "2024-02-15", "semiannual: the end date is in a leap year", frequency="semiannual"),
    yf("act_365_l", "2024-08-15", "2025-02-15", "semiannual: the end date is in a common year", frequency="semiannual"),
    yf("act_365_l", "2024-08-15", "2025-02-15", "frequency is needed"),
    yf("nl_365", "2024-01-01", "2025-01-01", "29 February 2024 is not counted"),
    yf("nl_365", "2024-02-29", "2024-03-01", "29 February as the first day is not after start"),
    yf("nl_365", "2023-12-31", "2028-03-01", "two 29 Februaries"),
    yf("30_360", "2007-01-31", "2007-03-31", "ISDA 4.16(f): D1 31 → 30, then D2 31 → 30"),
    yf("30_360", "2007-01-30", "2007-03-31", "D1 30, D2 31 → 30"),
    yf("30_360", "2007-01-29", "2007-03-31", "D1 29: D2 stays 31"),
    yf("30_360", "2007-02-28", "2007-03-31", "Bond Basis has no February rule"),
    yf("30e_360", "2007-01-29", "2007-03-31", "ISDA 4.16(g): D2 31 → 30 whatever D1"),
    yf("30e_360", "2007-02-28", "2007-08-31", "February end stays 28"),
    yf("30e_360_isda", "2007-02-28", "2007-08-31", "ISDA 4.16(h): the last day of February → 30", maturity="2008-02-29"),
    yf("30e_360_isda", "2007-08-31", "2008-02-29", "end is the maturity in February: D2 stays 29", maturity="2008-02-29"),
    yf("30e_360_isda", "2007-08-31", "2008-02-29", "end is the last day of February but not the maturity: → 30", maturity="2009-02-28"),
    yf("30e_360_isda", "2007-08-31", "2008-02-29", "a February end needs the maturity"),
    yf("30e_360_isda", "2007-01-31", "2007-04-30", "no February: maturity is not needed"),
    yf("30_360_us", "2007-02-28", "2008-02-29", "SIA: both the last day of February → both 30"),
    yf("30_360_us", "2007-02-28", "2007-03-31", "SIA: D1 the last day of February → 30, then D2 31 → 30"),
    yf("30_360_us", "2007-01-31", "2007-03-31", "SIA: D2 31 and D1 31 → 30"),
    yf("30_360_us", "2007-01-15", "2007-03-31", "SIA: D2 31 stays when D1 is 15"),
    yf("bus_252", "2026-12-21", "2027-01-04", "Brazil's business days: weekends and two holidays out",
       holidays=["2026-12-25", "2027-01-01"]),
    yf("bus_252", "2026-12-21", "2026-12-28", "without holidays only weekends"),
    yf("one_one", "2026-01-01", "2026-04-01", "ISDA 4.16(a): 1"),
    yf("act_360", "2026-02-01", "2026-01-01", "end before start"),
    yf("act_act_icma", "2026-01-01", "2026-07-01", "ICMA needs the reference period"),
    yf("act_act_icma", "2026-01-01", "2026-07-01", "only one end of the reference period", frequency="semiannual", reference_start="2026-01-01"),
    yf("act_act_icma", "2025-12-01", "2026-07-01", "the period starts before its reference period", frequency="semiannual",
       reference_start="2026-01-01", reference_end="2026-07-01"),
]



def loan(note, value, rounding=None, day_count=None, check=None, terms=True):
    """terms fills the loan's terms the case leaves out with the usual ones (they have no defaults in the contract)."""
    if terms:
        value = {"interest": "periodic", "frequency": "monthly", **value}
        if len(value.get("rates", [])) > 1:
            value = {"rate_change": "next_period", **value}
    params = {"rounding": rounding or {"scale": 2, "mode": "half_up"}}
    if day_count:
        params["day_count"] = day_count
    c = {"params": params, "value": value, "note": note}
    if check:
        c["check"] = check
    return c


R5 = [{"from": "2026-01-01", "rate": "0.05"}]
LPR = [{"from": "2026-01-01", "rate": "0.0305"}]
schedule_cases = [
    loan("中国人民银行公告〔2021〕第3号 annex, example 2: 1,000,000 over 240 months at 5%, 等额本息 from the end of the first month: 6599.6 a month (to one decimal)",
         {"principal": "1000000", "start": "2026-01-31", "method": "annuity", "rates": R5, "periods": 240},
         rounding={"scale": 1, "mode": "half_up"}, check={"instalment": "6599.6"}),
    loan("the same loan in cents: 6599.56; the last instalment repays the balance",
         {"principal": "1000000", "start": "2026-01-31", "method": "annuity", "rates": R5, "periods": 240},
         check={"instalment": "6599.56"}),
    loan("等额本息 over 12 months at an LPR-like 3.05%; month ends from 31 January keep the 31st where the month has one",
         {"principal": "120000", "start": "2026-01-31", "method": "annuity", "rates": LPR, "periods": 12}),
    loan("等额本金 over 12 months: 10000 of principal a month plus the interest on the balance",
         {"principal": "120000", "start": "2026-01-31", "method": "equal_principal", "rates": LPR, "periods": 12}),
    loan("等额本金 with a principal that does not divide: the last period takes the rest",
         {"principal": "100000", "start": "2026-01-10", "method": "equal_principal", "rates": R5, "periods": 3}),
    loan("先息后本 quarterly", {"principal": "500000", "start": "2026-03-20", "method": "interest_only", "rates": R5,
                             "frequency": "quarterly", "periods": 4}),
    loan("到期一次还本付息 after 12 months, simple interest of the 12 periods",
         {"principal": "100000", "start": "2026-01-15", "method": "bullet", "rates": [{"from": "2026-01-01", "rate": "0.0435"}], "periods": 12}),
    loan("到期一次还本付息 on one date by actual days ÷ 360",
         {"principal": "100000", "start": "2026-01-15", "method": "bullet", "rates": [{"from": "2026-01-01", "rate": "0.0435"}],
          "interest": "actual_days", "dates": ["2026-10-20"]}, day_count="act_360"),
    loan("sistema francés, interest by actual days ÷ 365 on the balance; the instalment from the periodic rate",
         {"principal": "150000", "start": "2026-02-10", "method": "annuity", "rates": [{"from": "2026-01-01", "rate": "0.0325"}],
          "interest": "actual_days", "periods": 6}, day_count="act_365_fixed"),
    loan("an odd first period: paid out on the 5th, due on the 20th; the first interest is by days ÷ 360",
         {"principal": "60000", "start": "2026-03-05", "method": "annuity", "rates": R5, "periods": 6,
          "first_payment": "2026-04-20"}, day_count="act_360"),
    loan("an odd first period needs day_count",
         {"principal": "60000", "start": "2026-03-05", "method": "annuity", "rates": R5, "periods": 6, "first_payment": "2026-04-20"}),
    loan("floating: the rate changes on a due date, the instalment is computed again on the balance over the periods left",
         {"principal": "240000", "start": "2026-01-15", "method": "annuity", "periods": 12, "instalment_on_rate_change": "recompute",
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-07-15", "rate": "0.0390"}]}),
    loan("floating, next_period: a change on 1 January inside a period applies from the next period",
         {"principal": "240000", "start": "2025-10-15", "method": "annuity", "periods": 6, "instalment_on_rate_change": "recompute",
          "rates": [{"from": "2025-01-01", "rate": "0.0420"}, {"from": "2026-01-01", "rate": "0.0350"}]}),
    loan("floating, split_days: the period across 1 January is charged by days at each rate (repricing on 1 January as LPR loans do)",
         {"principal": "240000", "start": "2025-10-15", "method": "annuity", "periods": 6, "rate_change": "split_days", "instalment_on_rate_change": "recompute",
          "rates": [{"from": "2025-01-01", "rate": "0.0420"}, {"from": "2026-01-01", "rate": "0.0350"}]}, day_count="act_360"),
    loan("floating, keep: the rate falls, the instalment stays and the loan ends early, its last period repaying the balance",
         {"principal": "240000", "start": "2026-01-15", "method": "annuity", "periods": 36, "instalment_on_rate_change": "keep",
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-07-15", "rate": "0.0050"}]}),
    loan("floating, keep: the rate rises, due dates continue monthly past the twelfth on the day of the month of start",
         {"principal": "240000", "start": "2026-01-31", "method": "annuity", "periods": 12, "instalment_on_rate_change": "keep",
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-07-31", "rate": "0.0900"}]}),
    loan("floating, keep, with due dates given: more dates follow the last one given at the frequency",
         {"principal": "30000", "start": "2026-01-30", "method": "annuity", "instalment_on_rate_change": "keep",
          "dates": ["2026-03-02", "2026-03-30", "2026-04-30"],
          "rates": [{"from": "2026-01-01", "rate": "0.05"}, {"from": "2026-03-30", "rate": "0.40"}]}, day_count="act_360"),
    loan("floating, keep: a rate whose interest is not below the instalment never repays",
         {"principal": "240000", "start": "2026-01-15", "method": "annuity", "periods": 12, "instalment_on_rate_change": "keep",
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-03-15", "rate": "3"}]}),
    loan("floating, keep: the term would pass the configured limit (1200 periods)",
         {"principal": "1000", "start": "2026-01-15", "method": "annuity", "periods": 1199, "instalment_on_rate_change": "keep",
          "rates": [{"from": "2026-01-01", "rate": "0.01"}, {"from": "2026-02-15", "rate": "0.012"}]}),
    loan("interest (periodic or actual_days) has no default",
         {"principal": "1000", "start": "2026-02-01", "method": "annuity", "rates": R5, "periods": 2, "frequency": "monthly"}, terms=False),
    loan("frequency has no default",
         {"principal": "1000", "start": "2026-02-01", "method": "annuity", "rates": R5, "periods": 2, "interest": "periodic"}, terms=False),
    loan("with more than one rate, rate_change (next_period or split_days) has no default",
         {"principal": "120000", "start": "2026-01-15", "method": "equal_principal", "periods": 6, "interest": "periodic", "frequency": "monthly",
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-04-15", "rate": "0.0360"}]}, terms=False),
    loan("an annuity with more than one rate must say what a rate change does to the instalment",
         {"principal": "240000", "start": "2026-01-15", "method": "annuity", "periods": 12,
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-07-15", "rate": "0.0390"}]}),
    loan("floating 等额本金: the principal part stays, the interest follows the rate",
         {"principal": "120000", "start": "2026-01-15", "method": "equal_principal", "periods": 6,
          "rates": [{"from": "2026-01-01", "rate": "0.0420"}, {"from": "2026-04-15", "rate": "0.0360"}]}),
    loan("Euribor + margin floored at zero by the caller (Ley 5/2019 article 21.3): a zero rate gives principal ÷ periods",
         {"principal": "90000", "start": "2026-01-01", "method": "annuity", "periods": 3,
          "rates": [{"from": "2026-01-01", "rate": "0"}]}),
    loan("weekly instalments", {"principal": "5200", "start": "2026-01-05", "method": "annuity", "rates": [{"from": "2026-01-01", "rate": "0.12"}],
                              "frequency": "weekly", "periods": 4}),
    loan("explicit due dates moved for holidays by the caller",
         {"principal": "30000", "start": "2026-01-30", "method": "annuity", "rates": R5,
          "dates": ["2026-03-02", "2026-03-30", "2026-04-30"]}),
    loan("rounding down to whole units (scale 0)",
         {"principal": "100000", "start": "2026-01-15", "method": "annuity", "rates": R5, "periods": 3},
         rounding={"scale": 0, "mode": "down"}),
    loan("a long first period whose interest exceeds the instalment",
         {"principal": "100000", "start": "2026-01-01", "method": "annuity", "rates": [{"from": "2026-01-01", "rate": "0.30"}], "periods": 24,
          "first_payment": "2027-12-01"}, day_count="act_360"),
    loan("the first rate starts after the loan", {"principal": "1000", "start": "2025-12-01", "method": "annuity", "rates": R5, "periods": 2}),
    loan("rates out of order", {"principal": "1000", "start": "2026-02-01", "method": "annuity", "periods": 2, "instalment_on_rate_change": "recompute",
                                "rates": [{"from": "2026-01-01", "rate": "0.05"}, {"from": "2026-01-01", "rate": "0.04"}]}),
    loan("periods or dates are needed", {"principal": "1000", "start": "2026-02-01", "method": "annuity", "rates": R5}),
    loan("more periods than the configured limit (1200)", {"principal": "1000", "start": "2026-02-01", "method": "annuity", "rates": R5, "periods": 1201}),
    loan("a principal of zero", {"principal": "0", "start": "2026-02-01", "method": "annuity", "rates": R5, "periods": 2}),
    loan("due dates must increase", {"principal": "1000", "start": "2026-02-01", "method": "annuity", "rates": R5,
                                     "dates": ["2026-03-01", "2026-03-01"]}),
]



def tv(note, value, check=None, rounding=None, rate_rounding=None, terms=True):
    if terms and "due" not in value and ("payment" in value or value["solve"] == "payment"):
        value = {**value, "due": "end"}
    c = {"params": {"rounding": rounding or {"scale": 2, "mode": "half_up"},
                    "rate_rounding": rate_rounding or {"places": 9, "mode": "half_even"}}, "value": value, "note": note}
    if check:
        c["check"] = check
    return c


time_value_cases = [
    tv("Microsoft Excel PMT example: PMT(8%/12, 10, 10000) = -1037.03",
       {"solve": "payment", "rate": "0.006666666666666666666666666666666667", "periods": "10", "present_value": "10000"},
       {"result": "-1037.03"}),
    tv("Excel FV example: FV(6%/12, 10, -200, -500, 1) = 2581.40",
       {"solve": "future_value", "rate": "0.005", "periods": "10", "payment": "-200", "present_value": "-500", "due": "start"},
       {"result": "2581.40"}),
    tv("Excel PV example: PV(0.08/12, 12*20, 500, , 0) = -59777.15",
       {"solve": "present_value", "rate": "0.006666666666666666666666666666666667", "periods": "240", "payment": "500"},
       {"result": "-59777.15"}),
    tv("Excel NPER example: NPER(12%/12, -100, -1000, 10000, 1) = 59.6738657",
       {"solve": "periods", "rate": "0.01", "payment": "-100", "present_value": "-1000", "future_value": "10000", "due": "start"},
       {"result": "59.673865674"}),
    tv("Excel RATE example: RATE(4*12, -200, 8000) = 0.77% a month",
       {"solve": "rate", "periods": "48", "payment": "-200", "present_value": "8000"}, {"result": "0.007701472"}),
    tv("复利: 10000 at 3% a year for 10 years", {"solve": "future_value", "rate": "0.03", "periods": "10", "present_value": "-10000"}),
    tv("compound over a fractional number of periods", {"solve": "future_value", "rate": "0.04", "periods": "2.5", "present_value": "-1000"}),
    tv("a zero rate: payments add up", {"solve": "payment", "rate": "0", "periods": "4", "present_value": "1000"}),
    tv("periods at a zero rate", {"solve": "periods", "rate": "0", "payment": "-250", "present_value": "1000"}),
    tv("the rate that doubles money in 7 periods", {"solve": "rate", "periods": "7", "present_value": "-100", "future_value": "200"}),
    tv("a negative rate", {"solve": "rate", "periods": "2", "present_value": "-100", "future_value": "98"}),
    tv("periods that cannot pay off the loan", {"solve": "periods", "rate": "0.01", "payment": "-5", "present_value": "1000"}),
    tv("no rate when every amount has the same sign", {"solve": "rate", "periods": "5", "present_value": "100", "payment": "10"}),
    tv("rate is needed unless solved", {"solve": "payment", "periods": "10", "present_value": "100"}),
    tv("due (end or start) has no default when there is a payment", {"solve": "payment", "rate": "0.01", "periods": "10", "present_value": "100"}, terms=False),
    tv("rounding by the request: ceiling to cents", {"solve": "payment", "rate": "0.01", "periods": "3", "present_value": "100"},
       rounding={"scale": 2, "mode": "ceiling"}),
]



def acc(note, value, dc="act_360", how="segment", rounding=None):
    return {"params": {"rounding": rounding or {"scale": 2, "mode": "half_up"}, "day_count": dc, "round": how},
            "value": value, "note": note}


PEN = [{"from": "2026-01-01", "rate": "0.06525"}]
accrual_cases = [
    acc("罚息 on overdue principal of 10000 for 46 days at 4.35% raised by 50% (银发〔2003〕251号 article 3 allows 30% to 50%), ÷ 360",
        {"from": "2026-03-15", "to": "2026-04-30", "balances": [{"from": "2026-03-15", "amount": "10000"}], "rates": PEN}),
    acc("罚息 with a partial repayment on 1 April lowering the overdue principal",
        {"from": "2026-03-15", "to": "2026-04-30", "rates": PEN,
         "balances": [{"from": "2026-03-15", "amount": "10000"}, {"from": "2026-04-01", "amount": "6000"}]}),
    acc("复利 on 362.50 of unpaid interest at the penalty rate, capitalised each month end",
        {"from": "2026-01-21", "to": "2026-04-21", "rates": PEN, "balances": [{"from": "2026-01-21", "amount": "362.50"}],
         "capitalise": ["2026-01-31", "2026-02-28", "2026-03-31"]}),
    acc("interés de demora of Ley 5/2019 article 25: contract 3.10% + 3 points on overdue principal, ÷ 365, not capitalised",
        {"from": "2026-05-01", "to": "2026-08-01", "balances": [{"from": "2026-05-01", "amount": "1500"}],
         "rates": [{"from": "2026-01-01", "rate": "0.0610"}]}, dc="act_365_fixed"),
    acc("按日计息: daily interest in cents times the days", {"from": "2026-03-01", "to": "2026-04-01",
                                                           "balances": [{"from": "2026-01-01", "amount": "123456.78"}], "rates": [{"from": "2026-01-01", "rate": "0.0365"}]},
        how="day"),
    acc("rounded only in total", {"from": "2026-03-01", "to": "2026-04-01", "rates": [{"from": "2026-01-01", "rate": "0.0365"}],
                                 "balances": [{"from": "2026-01-01", "amount": "123456.78"}, {"from": "2026-03-10", "amount": "100000.01"},
                                              {"from": "2026-03-20", "amount": "77777.77"}]}, how="total"),
    acc("each segment rounded", {"from": "2026-03-01", "to": "2026-04-01", "rates": [{"from": "2026-01-01", "rate": "0.0365"}],
                                "balances": [{"from": "2026-01-01", "amount": "123456.78"}, {"from": "2026-03-10", "amount": "100000.01"},
                                             {"from": "2026-03-20", "amount": "77777.77"}]}),
    acc("a rate change and a deposit 结息 on 20 March (quarter-end month), act_365_fixed",
        {"from": "2025-12-21", "to": "2026-06-21", "balances": [{"from": "2025-12-21", "amount": "50000"}],
         "rates": [{"from": "2025-01-01", "rate": "0.0015"}, {"from": "2026-02-01", "rate": "0.0010"}],
         "capitalise": ["2026-03-21", "2026-06-21"]}, dc="act_365_fixed"),
    acc("act_act_isda across the turn of a year into a leap year", {"from": "2027-12-01", "to": "2028-02-01",
                                                                  "balances": [{"from": "2027-12-01", "amount": "1000000"}], "rates": [{"from": "2027-01-01", "rate": "0.05"}]}, dc="act_act_isda"),
    acc("act_act_isda by day: each day of 2028 is 1/366", {"from": "2027-12-30", "to": "2028-01-03",
                                                         "balances": [{"from": "2027-12-01", "amount": "1000000"}], "rates": [{"from": "2027-01-01", "rate": "0.05"}]},
        dc="act_act_isda", how="day"),
    acc("30/360 interest on a month", {"from": "2026-01-31", "to": "2026-02-28", "balances": [{"from": "2026-01-31", "amount": "1000"}],
                                       "rates": PEN}, dc="30_360"),
    acc("a day is not a fixed fraction of a year under 30/360", {"from": "2026-01-31", "to": "2026-02-28",
                                                               "balances": [{"from": "2026-01-31", "amount": "1000"}], "rates": PEN}, dc="30_360", how="day"),
    acc("the balance starts too late", {"from": "2026-03-15", "to": "2026-04-30", "balances": [{"from": "2026-03-16", "amount": "1"}], "rates": PEN}),
    acc("end before start", {"from": "2026-03-15", "to": "2026-03-01", "balances": [{"from": "2026-03-15", "amount": "1"}], "rates": PEN}),
    acc("capitalisation dates must be inside the period and increase", {"from": "2026-03-15", "to": "2026-04-30",
                                                                      "balances": [{"from": "2026-03-15", "amount": "1"}], "rates": PEN, "capitalise": ["2026-05-01"]}),
]



def irr(note, kind, flows, places=9, dc=None, check=None, terms=True):
    params = {"kind": kind, "rate_rounding": {"places": places, "mode": "half_even"}}
    if terms and kind == "dated" and not dc:
        dc = "act_365_fixed"
    if dc:
        params["day_count"] = dc
    c = {"params": params, "value": {"flows": flows}, "note": note}
    if check:
        c["check"] = check
    return c


def p(*xs): return [{"amount": x} for x in xs]
def d(*pairs): return [{"date": a, "amount": b} for a, b in pairs]


internal_cases = [
    irr("Microsoft Excel IRR example: -70000 then 12000, 15000, 18000, 21000: -2.1%", "periodic",
        p("-70000", "12000", "15000", "18000", "21000"), 3, check={"rate": "-0.021"}),
    irr("Excel IRR example with a fifth year of 26000: 8.7%", "periodic",
        p("-70000", "12000", "15000", "18000", "21000", "26000"), 3, check={"rate": "0.087"}),
    irr("Excel XIRR example: 0.373362535 (Excel's iteration stops near the root; the root to 9 places is 0.373362534)", "dated",
        d(("2008-01-01", "-10000"), ("2008-03-01", "2750"), ("2008-10-30", "4250"), ("2009-02-15", "3250"), ("2009-04-01", "2750"))),
    irr("dated flows in any order", "dated",
        d(("2009-04-01", "2750"), ("2008-01-01", "-10000"), ("2008-10-30", "4250"), ("2009-02-15", "3250"), ("2008-03-01", "2750"))),
    irr("dated with act_act_isda times", "dated", d(("2023-07-01", "-1000"), ("2024-07-01", "60"), ("2025-07-01", "1060")), dc="act_act_isda"),
    irr("two rates: -100, 230, -132 has 10% and 20%", "periodic", p("-100", "230", "-132")),
    irr("no rate: the flows do not change sign", "periodic", p("100", "50", "25")),
    irr("no rate although the signs change: 1 - 3v + 3v² is never zero", "periodic", p("1", "-3", "3")),
    irr("a loss of 99%: -0.99", "periodic", p("-100", "1")),
    irr("a zero rate", "periodic", p("-300", "100", "100", "100")),
    irr("a dated flow without a date", "dated", [{"date": "2026-01-01", "amount": "-1"}, {"amount": "2"}]),
    irr("dated flows need day_count: it has no default", "dated", d(("2026-01-01", "-1"), ("2027-01-01", "2")), terms=False),
]

apr_cases = [
    {"params": {"method": "irr_compound", "frequency": "annual", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": p("-100000", "0", "110000")},
     "note": "中国人民银行公告〔2021〕第3号 annex, example 1: 100000 repaid with 110000 after 2 years: about 4.88%", "check": {"rate": "0.0488"}},
    {"params": {"method": "irr_compound", "frequency": "monthly", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": p("-1000000", *["6599.6"] * 240)},
     "note": "example 2: 1,000,000, 240 monthly 6599.6: IRR method about 5.12%", "check": {"rate": "0.0512"}},
    {"params": {"method": "irr_simple", "frequency": "monthly", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": p("-1000000", *["6599.6"] * 240)},
     "note": "example 2, simple: about 5%", "check": {"rate": "0.0500"}},
    {"params": {"method": "irr_compound", "frequency": "monthly", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": p("-99000", *["8833.3"] * 12)},
     "note": "example 3: 100000 less a 1000 service fee, 12 monthly 8833.3: IRR method about 13.58%", "check": {"rate": "0.1358"}},
    {"params": {"method": "irr_simple", "frequency": "monthly", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": p("-99000", *["8833.3"] * 12)},
     "note": "example 3, simple: about 12.80%", "check": {"rate": "0.1280"}},
    {"params": {"method": "eu_ccd", "applicable_on": "2026-01-15", "time_unit": "months", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": d(("2026-01-15", "-1000"), *[(f"2026-{m:02d}-15", "90") for m in range(2, 13)], ("2027-01-15", "90"))},
     "note": "Directive 2008/48/EC annex I: 1000 repaid in 12 monthly 90, equal months; one decimal of the percentage, 5 or more rounding up (remark (d))"},
    {"params": {"method": "eu_ccd", "applicable_on": "2026-01-15", "time_unit": "days_365", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": d(("2026-01-15", "-1000"), *[(f"2026-{m:02d}-15", "90") for m in range(2, 13)], ("2027-01-15", "90"))},
     "note": "the same flows with times in days ÷ 365"},
    {"params": {"method": "eu_ccd", "applicable_on": "2027-11-20", "time_unit": "days_leap", "rate_rounding": {"places": 5, "mode": "half_up"}},
     "value": {"flows": d(("2027-11-20", "-2000"), ("2028-02-20", "700"), ("2028-05-20", "700"), ("2028-08-20", "700"))},
     "note": "days in the leap year 2028 count 1/366"},
    {"params": {"method": "eu_ccd", "applicable_on": "2026-01-31", "time_unit": "months", "rate_rounding": {"places": 5, "mode": "half_up"}},
     "value": {"flows": d(("2026-01-31", "-500"), ("2026-01-31", "25"), ("2026-03-10", "260"), ("2026-04-30", "260"))},
     "note": "a fee taken at the drawdown; a first instalment 1 month and 10 days later: 1/12 + 10/365"},
    {"params": {"method": "eu_ccd", "applicable_on": "2026-01-05", "time_unit": "weeks", "rate_rounding": {"places": 4, "mode": "half_up"}},
     "value": {"flows": d(("2026-01-05", "-90"), ("2026-01-12", "30"), ("2026-01-19", "30"), ("2026-01-26", "31"))},
     "note": "weekly repayments, weeks of 1/52 year"},
    {"params": {"method": "eu_ccd", "applicable_on": "2027-11-20", "rate_rounding": {"places": 5, "mode": "half_up"}},
     "value": {"flows": d(("2027-11-20", "-1000"), ("2029-11-20", "1210"))},
     "note": "no time_unit: days_leap, so 2028 (a leap year) counts its 366 days as one year"},
    {"params": {"method": "eu_ccd", "time_unit": "days_365", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": d(("2026-01-15", "-1000"), ("2027-01-15", "1100"))}, "note": "eu_ccd needs applicable_on"},
    {"params": {"method": "eu_ccd", "applicable_on": "2009-03-01", "time_unit": "days_365", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": d(("2009-03-01", "-1000"), ("2010-03-01", "1100"))},
     "note": "before Directive 2008/48/EC applied (11 June 2010, article 27 as corrected) no version applies"},
    {"params": {"method": "eu_ccd", "applicable_on": "2026-11-20", "time_unit": "days_365", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": d(("2026-11-20", "-1000"), ("2027-11-20", "1100"))},
     "note": "Directive (EU) 2023/2225 applies from 20 November 2026 (articles 47 and 48): 10%",
     "check": {"rate": "0.100", "rules": ["Directive (EU) 2023/2225 annex III"]}},
    {"params": {"method": "irr_compound", "rate_rounding": {"places": 3, "mode": "half_up"}},
     "value": {"flows": p("-1000", "1100")}, "note": "irr methods need frequency"},
]

convert_cases = [
    {"params": {"rate_rounding": {"places": 6, "mode": "half_even"}}, "value": {"rate": "0.0525", "from": {"kind": "nominal", "periods": 4}, "to": {"kind": "effective"}},
     "note": "Microsoft Excel EFFECT example: EFFECT(5.25%, 4) = 0.053543", "check": {"rate": "0.053543"}},
    {"params": {"rate_rounding": {"places": 6, "mode": "half_even"}}, "value": {"rate": "0.053543", "from": {"kind": "effective"}, "to": {"kind": "nominal", "periods": 4}},
     "note": "Excel NOMINAL example: NOMINAL(5.3543%, 4) = 0.0525", "check": {"rate": "0.052500"}},
    {"params": {"rate_rounding": {"places": 10, "mode": "half_even"}}, "value": {"rate": "0.05", "from": {"kind": "continuous"}, "to": {"kind": "effective"}}, "note": "e^0.05 − 1"},
    {"params": {"rate_rounding": {"places": 10, "mode": "half_even"}}, "value": {"rate": "0.05", "from": {"kind": "effective"}, "to": {"kind": "continuous"}}, "note": "ln 1.05"},
    {"params": {"rate_rounding": {"places": 30, "mode": "half_even"}}, "value": {"rate": "-0.05", "from": {"kind": "effective"}, "to": {"kind": "continuous"}}, "note": "ln 0.95 to 30 places: below 1, so the logarithm uses ln 10"},
    {"params": {"rate_rounding": {"places": 10, "mode": "half_even"}}, "value": {"rate": "0.06", "from": {"kind": "effective"}, "to": {"kind": "periodic", "periods": 12}}, "note": "the monthly rate equivalent to 6% effective"},
    {"params": {"rate_rounding": {"places": 10, "mode": "half_even"}}, "value": {"rate": "0.004", "from": {"kind": "periodic", "periods": 12}, "to": {"kind": "nominal", "periods": 12}}, "note": "a periodic rate of 0.4% a month is 4.8% nominal monthly"},
    {"params": {"rate_rounding": {"places": 8, "mode": "half_even"}}, "value": {"rate": "0.02", "from": {"kind": "term", "years": "0.25"}, "to": {"kind": "effective"}}, "note": "2% over three months annualised by compounding"},
    {"params": {"rate_rounding": {"places": 8, "mode": "half_even"}}, "value": {"rate": "0.02", "from": {"kind": "term", "years": "0.25"}, "to": {"kind": "simple", "years": "0.25"}}, "note": "2% over three months as a simple annual rate: 8%"},
    {"params": {"rate_rounding": {"places": 8, "mode": "half_even"}}, "value": {"rate": "0.08", "from": {"kind": "simple", "years": "0.5"}, "to": {"kind": "effective"}}, "note": "8% simple over half a year: (1.04)² − 1"},
    {"params": {"rate_rounding": {"places": 8, "mode": "half_even"}}, "value": {"rate": "0.05", "from": {"kind": "nominal"}, "to": {"kind": "effective"}}, "note": "nominal needs periods"},
    {"params": {"rate_rounding": {"places": 8, "mode": "half_even"}}, "value": {"rate": "0.05", "from": {"kind": "effective"}, "to": {"kind": "term"}}, "note": "term needs years"},
]

eir_cases = [
    {"params": {"kind": "periodic", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 6, "mode": "half_even"}},
     "value": {"flows": p("-1000", "59", "59", "59", "59", "1309")},
     "note": "IAS 39 implementation guidance B.26 (as IFRS 9 B5.4): bought for 1000, principal 1250, coupon 4.7% (59): the effective rate the example rounds to 10% is 9.9953%; its table rounds unrounded amounts to units (100, 104, 109, 113, 119), these are rounded to cents each year",
     "check": {"rate": "0.099953"}},
    {"params": {"kind": "periodic", "rounding": {"scale": 0, "mode": "half_up"}, "rate_rounding": {"places": 6, "mode": "half_even"}},
     "value": {"flows": p("-1000", "59", "59", "59", "59", "1309"), "rate": "0.1"},
     "note": "the same bond at a given rate of 10%, rounded to units each year"},
    {"params": {"kind": "periodic", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": p("98000", "-3000", "-3000", "-103000")},
     "note": "a liability received net of 2000 of costs: carrying amounts negative"},
    {"params": {"kind": "dated", "day_count": "act_365_fixed", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": d(("2026-03-10", "-9700"), ("2026-09-30", "250"), ("2027-03-31", "250"), ("2027-09-30", "10250"))},
     "note": "dated flows, act_365_fixed: interest by (1 + r)^t − 1 for each interval"},
    {"params": {"kind": "dated", "day_count": "act_act_isda", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": d(("2027-06-30", "-10000"), ("2028-06-30", "400"), ("2029-06-30", "10400"))},
     "note": "dated flows, act_act_isda"},
    {"params": {"kind": "periodic", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": p("-100", "230", "-132")}, "note": "two rates"},
    {"params": {"kind": "periodic", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": p("-100", "-10")}, "note": "no rate"},
    {"params": {"kind": "dated", "rounding": {"scale": 2, "mode": "half_up"}, "rate_rounding": {"places": 8, "mode": "half_even"}},
     "value": {"flows": d(("2026-03-10", "-9700"), ("2027-03-10", "10250"))}, "note": "dated flows need day_count: it has no default"},
]



def method_terms(m):
    """The terms a depreciation method case leaves out, filled with the usual ones (the contract has no defaults)."""
    m = {"salvage": "0", "start_rule": "next_month", **m}
    if m["kind"] == "sum_of_years_digits":
        m = {"ascending": False, **m}
    if m["kind"] == "declining_balance":
        m = {"switch_to_straight_line": False, **m}
    return m


def dep(note, cost, start, method, group=None, fy=None, rounding=None, check=None, terms=True):
    if terms:
        method = method_terms(method)
        if group == "year" and not fy:
            fy = 12
    params = {"rounding": rounding or {"scale": 2, "mode": "half_up"}}
    if group:
        params["group"] = group
    if fy:
        params["fiscal_year_end_month"] = fy
    c = {"params": params, "value": {"cost": cost, "start": start, "method": method}, "note": note}
    if check:
        c["check"] = check
    return c


depreciation_cases = [
    dep("Microsoft Excel SLN example: SLN(30000, 7500, 10) = 2250 a year; by year from January",
        "30000", "2025-12-10", {"kind": "straight_line", "life_months": 120, "salvage": "7500"}, group="year",
        check={"rows.0.depreciation": "2250.00"}),
    dep("Excel DDB example: DDB(2400, 300, 10, 1) = 480, year 2 = 384; double declining by year, the last year to salvage",
        "2400", "2025-12-10", {"kind": "declining_balance", "life_months": 120, "salvage": "300", "factor": "2"}, group="year",
        check={"rows.0.depreciation": "480.00", "rows.1.depreciation": "384.00"}),
    dep("Excel SYD example: SYD(30000, 7500, 10, 1) = 4090.91, year 10 = 409.09; each month is rounded to cents (340.91), so the year adds to 4090.92",
        "30000", "2025-12-10", {"kind": "sum_of_years_digits", "life_months": 120, "salvage": "7500"}, group="year"),
    dep("双倍余额递减法 (企业会计准则第4号 应用指南): 原价 50000, 残值 2000, 5 年: 20000, 12000, 7200, then (10800 − 2000) ÷ 2 = 4400 twice",
        "50000", "2025-12-10", {"kind": "double_declining_cn", "life_months": 60, "salvage": "2000"}, group="year",
        check={"rows.0.depreciation": "20000.00", "rows.1.depreciation": "12000.00", "rows.2.depreciation": "7200.00",
               "rows.3.depreciation": "4400.00", "rows.4.depreciation": "4400.00"}),
    dep("年数总和法 monthly from the month after it is put to use (企业所得税法实施条例 article 59), 3 years",
        "36000", "2026-03-18", {"kind": "sum_of_years_digits", "life_months": 36, "salvage": "1800"}),
    dep("直线法 monthly, next month, 2 years", "24000", "2026-05-06", {"kind": "straight_line", "life_months": 24, "salvage": "1200"}),
    dep("straight-line from the month of start", "1200", "2026-05-06", {"kind": "straight_line", "life_months": 12, "start_rule": "this_month"}),
    dep("amortización lineal by days from 10 May (Ley 27/2014 article 12.1), 12 months: 22/31 of a month first, the rest in the 13th",
        "1200", "2026-05-10", {"kind": "straight_line", "life_months": 12, "start_rule": "day_pro_rata"}),
    dep("an intangible amortised over 5 years by fiscal year ending June", "100000", "2025-09-15",
        {"kind": "straight_line", "life_months": 60}, group="year", fy=6),
    dep("porcentaje constante (Ley 27/2014 article 12.1.b): 10 years, 2.5 × 10% = 25% of the book value, the last year the rest",
        "10000", "2025-12-01", {"kind": "declining_balance_es", "life_months": 120}, group="year"),
    dep("porcentaje constante: 4 years, 1.5 × 25% = 37.5%", "8000", "2025-12-01", {"kind": "declining_balance_es", "life_months": 48}, group="year"),
    dep("porcentaje constante: 20 years, 2.5 × 5% = 12.5%", "20000", "2025-12-01", {"kind": "declining_balance_es", "life_months": 240}, group="year"),
    dep("porcentaje constante: 6 years, 2 ÷ 6 = 33.33%", "6000", "2025-12-01", {"kind": "declining_balance_es", "life_months": 72}, group="year"),
    dep("porcentaje constante applies from 2015 (Ley 27/2014 disposición final duodécima): an earlier start has no rules",
        "6000", "2014-06-01", {"kind": "declining_balance_es", "life_months": 72}, group="year"),
    dep("双倍余额递减法 under 企业会计准则第4号 (2006) applies from 2007: an earlier start has no rules",
        "6000", "2006-06-01", {"kind": "double_declining_cn", "life_months": 60}, group="year"),
    dep("números dígitos ascending (Ley 27/2014 article 12.1.c)", "15000", "2025-12-01",
        {"kind": "sum_of_years_digits", "life_months": 60, "ascending": True}, group="year"),
    dep("declining balance 1.5 switching to straight-line (the spreadsheet VDB)", "10000", "2025-12-01",
        {"kind": "declining_balance", "life_months": 60, "salvage": "1000", "factor": "1.5", "switch_to_straight_line": True}, group="year"),
    dep("declining balance by day: the years of use spread over calendar months", "12000", "2026-03-16",
        {"kind": "declining_balance", "life_months": 24, "factor": "2", "start_rule": "day_pro_rata"}),
    dep("工作量法: 5 months of units out of 100000 km", "50000", "2026-01-20",
        {"kind": "units_of_production", "life_months": 60, "salvage": "5000", "total_units": "100000", "units": ["1200", "3400", "2500", "0", "4100"]}),
    dep("工作量法 reaching the total: the last month takes the rest", "1000", "2026-01-20",
        {"kind": "units_of_production", "life_months": 12, "total_units": "3", "units": ["1", "1", "1"]}),
    dep("accelerated methods need whole years", "1000", "2026-01-01", {"kind": "sum_of_years_digits", "life_months": 30}),
    dep("declining_balance needs factor", "1000", "2026-01-01", {"kind": "declining_balance", "life_months": 36}),
    dep("salvage above cost", "1000", "2026-01-01", {"kind": "straight_line", "life_months": 36, "salvage": "1001"}),
    dep("units of production needs total_units", "1000", "2026-01-01", {"kind": "units_of_production", "life_months": 36, "units": ["1"]}),
    dep("salvage has no default (give 0 when there is none)", "1000", "2026-01-01",
        {"kind": "straight_line", "life_months": 36, "start_rule": "next_month"}, terms=False),
    dep("start_rule has no default", "1000", "2026-01-01", {"kind": "straight_line", "life_months": 36, "salvage": "0"}, terms=False),
    dep("sum_of_years_digits needs ascending", "1000", "2026-01-01",
        {"kind": "sum_of_years_digits", "life_months": 36, "salvage": "0", "start_rule": "next_month"}, terms=False),
    dep("declining_balance needs switch_to_straight_line", "1000", "2026-01-01",
        {"kind": "declining_balance", "life_months": 36, "salvage": "0", "start_rule": "next_month", "factor": "2"}, terms=False),
    dep("rows by year need fiscal_year_end_month", "1000", "2026-01-01",
        {"kind": "straight_line", "life_months": 36, "salvage": "0", "start_rule": "next_month"}, group="year", terms=False),
]

def diff_terms(c):
    v = {**c["value"], "book": method_terms(c["value"]["book"]), "tax": method_terms(c["value"]["tax"])}
    return {**c, "params": {"fiscal_year_end_month": 12, **c["params"]}, "value": v}


difference_cases = [diff_terms(c) for c in [
    {"params": {"rounding": {"scale": 2, "mode": "half_up"}},
     "value": {"cost": "50000", "start": "2025-12-10", "book": {"kind": "straight_line", "life_months": 60, "salvage": "2000"},
               "tax": {"kind": "double_declining_cn", "life_months": 60, "salvage": "2000"}, "tax_rate": "0.25"},
     "note": "book straight-line, tax 双倍余额递减法 (accelerated depreciation allowed for tax), 25% 企业所得税: a deferred tax liability that reverses"},
    {"params": {"rounding": {"scale": 2, "mode": "half_up"}},
     "value": {"cost": "12000", "start": "2026-03-10", "book": {"kind": "straight_line", "life_months": 36},
               "tax": {"kind": "straight_line", "life_months": 60}},
     "note": "the tax life is longer than the book life (a deductible difference); no tax rate"},
    {"params": {"rounding": {"scale": 2, "mode": "half_up"}, "fiscal_year_end_month": 6},
     "value": {"cost": "10000", "start": "2026-03-10", "book": {"kind": "straight_line", "life_months": 48, "start_rule": "day_pro_rata"},
               "tax": {"kind": "declining_balance_es", "life_months": 48, "start_rule": "day_pro_rata"}, "tax_rate": "0.25"},
     "note": "Spain: tax by porcentaje constante, book straight-line, fiscal years ending June, 25% impuesto sobre sociedades"},
    {"params": {"rounding": {"scale": 2, "mode": "half_up"}},
     "value": {"cost": "1000", "start": "2026-01-01", "book": {"kind": "straight_line", "life_months": 12},
               "tax": {"kind": "declining_balance", "life_months": 12}}, "note": "the tax method's missing field is named"},
]] + [
    {"params": {"rounding": {"scale": 2, "mode": "half_up"}},
     "value": {"cost": "12000", "start": "2026-03-10", "book": method_terms({"kind": "straight_line", "life_months": 36}),
               "tax": method_terms({"kind": "straight_line", "life_months": 60})},
     "note": "fiscal_year_end_month has no default: the rows are fiscal years"},
]


def inv(note, method, value, rounding=None, ucr=None):
    params = {"method": method, "rounding": rounding or {"scale": 2, "mode": "half_up"}}
    if ucr:
        params["unit_cost_rounding"] = ucr
    return {"params": params, "value": value, "note": note}


MV = {"opening": {"quantity": "100", "cost": "1000"},
      "movements": [{"kind": "receipt", "quantity": "200", "cost": "2400"}, {"kind": "issue", "quantity": "150"},
                    {"kind": "receipt", "quantity": "100", "cost": "1300"}, {"kind": "issue", "quantity": "180"}]}
inventory_cases = [
    inv("先进先出: the issue of 150 takes the opening 100 at 10 and 50 at 12", "fifo", MV),
    inv("移动加权平均", "moving_average", MV),
    inv("月末一次加权平均: (1000 + 2400 + 1300) ÷ (100 + 200 + 100)", "periodic_average", MV),
    inv("移动加权平均 with the unit cost rounded to cents first (as 企业会计准则 textbooks present it)", "moving_average",
        {"opening": {"quantity": "3", "cost": "10"}, "movements": [{"kind": "receipt", "quantity": "7", "cost": "25"},
                                                                    {"kind": "issue", "quantity": "4"}, {"kind": "issue", "quantity": "6"}]},
        ucr={"scale": 2, "mode": "half_up"}),
    inv("月末一次加权平均 emptying the stock: the last issue takes the rest (倒挤)", "periodic_average",
        {"opening": {"quantity": "3", "cost": "10"}, "movements": [{"kind": "receipt", "quantity": "7", "cost": "25"},
                                                                    {"kind": "issue", "quantity": "4"}, {"kind": "issue", "quantity": "6"}]}),
    inv("先进先出 with a partial layer of a fractional quantity", "fifo",
        {"movements": [{"kind": "receipt", "quantity": "2.5", "cost": "10"}, {"kind": "receipt", "quantity": "3", "cost": "10"},
                       {"kind": "issue", "quantity": "4"}]}),
    inv("an issue of more than is on hand", "fifo", {"movements": [{"kind": "receipt", "quantity": "1", "cost": "5"}, {"kind": "issue", "quantity": "2"}]}),
    inv("a receipt needs its cost", "moving_average", {"movements": [{"kind": "receipt", "quantity": "1"}]}),
]


def lease(note, standard, value, check=None, rounding=None, terms=True):
    if terms:
        value = {"frequency": "monthly", "timing": "arrears", "rate_basis": "nominal", **value}
        if standard != "asc842_operating" and "rou_periods" not in value:
            value["rou_periods"] = len(value["payments"]) if len(value["payments"]) > 1 else value.get("periods", 1)
    c = {"params": {"standard": standard, "rounding": rounding or {"scale": 2, "mode": "half_up"}}, "value": value, "note": note}
    if check:
        c["check"] = check
    return c


lease_cases = [
    lease("IFRS 16 illustrative example 13: 10 years, 50000 a year in advance, 5%, initial direct costs 20000, incentive 5000: liability after the first payment 355391, right-of-use asset 420391, first year's interest 17770 and depreciation 42039",
          "ifrs16", {"commencement": "2026-01-01", "payments": ["50000"], "periods": 10, "frequency": "annual", "timing": "advance",
                     "rate": "0.05", "initial_direct_costs": "20000", "incentives": "5000"},
          check={"right_of_use": "420391", "rows.0.interest": "17770", "rows.0.depreciation": "42039"}, rounding={"scale": 0, "mode": "half_up"}),
    lease("monthly in arrears, 3 years, 4.2% nominal", "ifrs16",
          {"commencement": "2026-04-01", "payments": ["1000"], "periods": 36, "rate": "0.042"}),
    lease("payments that step up, effective annual rate, restoration costs and prepaid rent", "ifrs16",
          {"commencement": "2026-01-01", "payments": ["3000", "3000", "3000", "3000", "3300", "3300", "3300", "3300"], "frequency": "quarterly",
           "timing": "advance", "rate": "0.05", "rate_basis": "effective", "prepaid": "500", "restoration_costs": "1200"}),
    lease("ASC 842 finance lease depreciated over a longer useful life (ownership transfers)", "asc842_finance",
          {"commencement": "2026-01-01", "payments": ["10000"], "periods": 3, "frequency": "annual", "rate": "0.06", "rou_periods": 5}),
    lease("ASC 842 operating lease: a straight-line lease cost, the right-of-use asset reduced by cost less interest", "asc842_operating",
          {"commencement": "2026-01-01", "payments": ["10000", "10500", "11000"], "frequency": "annual", "rate": "0.06", "initial_direct_costs": "300"}),
    lease("frequency has no default", "ifrs16",
          {"commencement": "2026-01-01", "payments": ["1000"], "periods": 3, "timing": "arrears", "rate": "0.05", "rate_basis": "nominal", "rou_periods": 3}, terms=False),
    lease("timing (advance or arrears) has no default", "ifrs16",
          {"commencement": "2026-01-01", "payments": ["1000"], "periods": 3, "frequency": "annual", "rate": "0.05", "rate_basis": "nominal", "rou_periods": 3}, terms=False),
    lease("rate_basis (nominal or effective) has no default", "ifrs16",
          {"commencement": "2026-01-01", "payments": ["1000"], "periods": 3, "frequency": "annual", "timing": "arrears", "rate": "0.05", "rou_periods": 3}, terms=False),
    lease("rou_periods has no default under IFRS 16: the lease term or the useful life is the lessee's judgement", "ifrs16",
          {"commencement": "2026-01-01", "payments": ["1000"], "periods": 3, "frequency": "annual", "timing": "arrears", "rate": "0.05", "rate_basis": "nominal"}, terms=False),
]


write("yearFractions", "Expected results from tests/make (Python decimal); days checked against QuantLib 1.44 where it has the convention (tests/make/quantlib_check.py). Published examples assert their figures.",
      ops_loans.op_year_fraction, year_fraction_cases)
write("buildSchedules", "Expected results from tests/make (Python decimal, the contract's rules); published examples assert their figures.",
      ops_loans.op_schedule, schedule_cases)
write("solveTimeValues", "Expected results from tests/make; the spreadsheet examples (Microsoft Excel function reference, the same in LibreOffice Calc 25.2) assert their figures.",
      ops_loans.op_time_value, time_value_cases)
write("accrueInterest", "Expected results from tests/make (Python decimal); penalty uplifts and capitalisation are the cases' parameters, as the contract leaves them to the caller.",
      ops_loans.op_accrue, accrual_cases)
write("internalRates", "Expected results from tests/make (bisection in Python decimal); the spreadsheet examples assert their figures.",
      ops_rates.op_internal, internal_cases)
write("annualPercentageRates", "Expected results from tests/make; 中国人民银行公告〔2021〕第3号's annex examples assert their figures.",
      ops_rates.op_apr, apr_cases)
write("convertRates", "Expected results from tests/make; Excel's EFFECT and NOMINAL examples assert their figures.", ops_rates.op_convert, convert_cases)
write("amortiseEffectiveInterest", "Expected results from tests/make; IAS 39 IG B.26 asserts its table.", ops_rates.op_eir, eir_cases)
write("depreciate", "Expected results from tests/make; Excel's SLN, DDB and SYD examples and the 双倍余额递减法 example assert their figures.",
      ops_assets.op_depreciate, depreciation_cases)
write("compareDepreciation", "Expected results from tests/make.", ops_assets.op_compare, difference_cases)
write("costInventory", "Expected results from tests/make.", ops_assets.op_inventory, inventory_cases)
write("measureLeases", "Expected results from tests/make; IFRS 16 illustrative example 13 asserts its figures.", ops_assets.op_lease, lease_cases)
