"""Reference implementation of contract/openapi.yaml in Python's decimal module (34 significant digits, half to
even, as the contract's arithmetic), written from the contract's words alone, independently of the Go code. It
computes the expected results of tests/cases/*.json (cases.py); published examples in the cases check it."""
import calendar
import datetime as dt
from decimal import (Context, Decimal, ROUND_CEILING, ROUND_DOWN, ROUND_FLOOR, ROUND_HALF_DOWN, ROUND_HALF_EVEN,
                     ROUND_HALF_UP, ROUND_UP, localcontext)
from fractions import Fraction

C = Context(prec=34, rounding=ROUND_HALF_EVEN, Emax=10**6, Emin=-10**6)
D = Decimal
ONE, ZERO = D(1), D(0)


def mul(a, b): return C.multiply(a, b)
def div(a, b): return C.divide(a, b)
def add(a, b): return C.add(a, b)
def sub(a, b): return C.subtract(a, b)


def power(x, y):
    with localcontext(C) as c:
        return c.power(x, y)


MODES = {"half_even": ROUND_HALF_EVEN, "half_up": ROUND_HALF_UP, "half_down": ROUND_HALF_DOWN, "up": ROUND_UP,
         "down": ROUND_DOWN, "ceiling": ROUND_CEILING, "floor": ROUND_FLOOR}


def rnd(x, places, mode):
    if mode == "half_ceiling":
        mode = "half_up" if x >= 0 else "half_down"
    if mode == "half_floor":
        mode = "half_down" if x >= 0 else "half_up"
    with localcontext() as c:
        c.prec = 200
        r = D(x).quantize(D(1).scaleb(-places), rounding=MODES[mode])
    return r if r != 0 else r.copy_abs()


def fixed(x, places, mode="half_even"):
    return format(rnd(x, places, mode), "f")


def trim(x):
    s = format(D(x), "f")
    if "." in s:
        s = s.rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def sig(x):
    return trim(C.plus(D(x)))



def day(s): return dt.date.fromisoformat(s)
def iso(d): return d.isoformat()
def leap(y): return calendar.isleap(y)
def mdays(y, m): return calendar.monthrange(y, m)[1]
def last_of_month(d): return d.day == mdays(d.year, d.month)


def add_months(d, n):
    t = d.year * 12 + d.month - 1 + n
    y, m = divmod(t, 12)
    return dt.date(y, m + 1, min(d.day, mdays(y, m + 1)))


PPY = {"weekly": 52, "fortnightly": 26, "monthly": 12, "bimonthly": 6, "quarterly": 4, "semiannual": 2, "annual": 1}


def step(d, f, n):
    if f == "weekly":
        return d + dt.timedelta(days=7 * n)
    if f == "fortnightly":
        return d + dt.timedelta(days=14 * n)
    return add_months(d, n * 12 // PPY[f])


def feb29s(a, b):
    return sum(1 for y in range(a.year, b.year + 1) if leap(y) and a < dt.date(y, 2, 29) <= b)



class Missing(Exception):
    def __init__(self, field): self.field = field


class Problem(Exception):
    def __init__(self, problem, field=None): self.problem, self.field = problem, field


def year_fraction(conv, a, b, freq=None, maturity=None, ref=None, holidays=()):
    """(days, Fraction) per the contract's DayCount."""
    if b < a:
        raise Problem("end_before_start")
    days = (b - a).days
    if conv == "act_360":
        return days, Fraction(days, 360)
    if conv == "act_365_fixed":
        return days, Fraction(days, 365)
    if conv == "act_365_l":
        if freq is None:
            raise Missing("frequency")
        den = 366 if (freq == "annual" and feb29s(a, b) > 0) or (freq != "annual" and leap(b.year)) else 365
        return days, Fraction(days, den)
    if conv == "act_act_isda":
        f = Fraction(0)
        d = a
        while d < b:
            nxt = min(dt.date(d.year + 1, 1, 1), b)
            f += Fraction((nxt - d).days, 366 if leap(d.year) else 365)
            d = nxt
        return days, f
    if conv == "act_act_icma":
        if ref is None:
            raise Missing("reference_start")
        if freq is None:
            raise Missing("frequency")
        rs, re_ = ref
        if not (rs <= a and b <= re_ and rs < re_):
            raise Problem("outside_reference_period")
        return days, Fraction(days, PPY[freq] * (re_ - rs).days)
    if conv == "act_act_afb":
        years, t = 0, b
        while True:
            back = add_months(t, -12)
            if back.month == 2 and back.day == 28 and leap(back.year):
                back = dt.date(back.year, 2, 29)
            if back < a:
                break
            years, t = years + 1, back
        den = 366 if any(leap(y) and a <= dt.date(y, 2, 29) < t for y in range(a.year, t.year + 1)) else 365
        return days, years + Fraction((t - a).days, den)
    if conv == "nl_365":
        n = days - feb29s(a, b)
        return n, Fraction(n, 365)
    if conv == "bus_252":
        n = sum(1 for i in range(days) if (a + dt.timedelta(i)).weekday() < 5 and (a + dt.timedelta(i)) not in holidays)
        return n, Fraction(n, 252)
    if conv == "one_one":
        return days, Fraction(1)
    d1, d2 = a.day, b.day
    if conv == "30_360":
        if d1 == 31:
            d1 = 30
        if d2 == 31 and d1 == 30:
            d2 = 30
    elif conv == "30e_360":
        d1, d2 = min(d1, 30), min(d2, 30)
    elif conv == "30e_360_isda":
        if last_of_month(a):
            d1 = 30
        if last_of_month(b):
            if b.month == 2 and maturity is None:
                raise Missing("maturity")
            if b.month != 2 or b != maturity:
                d2 = 30
    elif conv == "30_360_us":
        feb1 = a.month == 2 and last_of_month(a)
        if feb1 and b.month == 2 and last_of_month(b):
            d2 = 30
        if feb1:
            d1 = 30
        if d2 == 31 and d1 >= 30:
            d2 = 30
        if d1 == 31:
            d1 = 30
    n = 360 * (b.year - a.year) + 30 * (b.month - a.month) + d2 - d1
    return n, Fraction(n, 360)


def frac_times(f, x):
    """x × f with one rounding, as x × num ÷ den."""
    return div(D(x) * f.numerator, D(f.denominator))



def roots(f, places, mode, lo=D("-0.9999999999"), hi=D(1000), guesses=None):
    """Every root of f in (−1, 1000], rounded by mode at places: brackets from sign changes on a fine grid (or
    the brackets given), narrowed by bisection until both ends round alike."""
    if guesses is None:
        grid = [D(-1) + D(10) ** -k for k in (10, 8, 6, 4, 3, 2)] + [D(i) / 1000 for i in range(-990, 3001)] + \
               [D(x) for x in (4, 5, 7, 10, 20, 50, 100, 200, 500, 1000)]
        brackets, prev = [], None
        for r in grid:
            v = f(r)
            if v == 0:
                brackets.append((r, r))
            elif prev is not None and prev[1] != 0 and (v > 0) != (prev[1] > 0):
                brackets.append((prev[0], r))
            prev = (r, v)
    else:
        brackets = guesses
    out = []
    for a, b in brackets:
        if a == b:
            x = rnd(a, places, mode)
        else:
            fa = f(a)
            for _ in range(400):
                if rnd(a, places, mode) == rnd(b, places, mode):
                    break
                m = div(add(a, b), D(2))
                fm = f(m)
                if fm == 0:
                    a = b = m
                    break
                if (fm > 0) == (fa > 0):
                    a, fa = m, fm
                else:
                    b = m
            x = rnd(a, places, mode)
        if not out or out[-1] != x:
            out.append(x)
    return out


def npv_dated(amounts, times):
    """Σ a × (1 + r)^−t, t as Fractions."""
    def f(r):
        if 1 + r <= 0:
            return ZERO
        s = ZERO
        for a, t in zip(amounts, times):
            s = add(s, mul(a, power(add(ONE, r), div(D(-t.numerator), D(t.denominator)))))
        return s
    return f


def sign_changes(xs):
    n, last = 0, 0
    for x in xs:
        s = (x > 0) - (x < 0)
        if s and last and s != last:
            n += 1
        if s:
            last = s
    return n
