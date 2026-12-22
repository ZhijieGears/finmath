"""Makes the expected values in this folder, by other ways than the crate goes.

python -m venv v && v/bin/pip install QuantLib==1.44.1 numpy-financial==1.1.0 pyxirr==0.10.8 mpmath==1.4.1
v/bin/python make.py

Fractions of whole numbers instead of decimals, every day by itself instead of stretches of days, and
other people's libraries where there are some. Amounts are in the smallest unit.
"""
import datetime as dt
import random
from decimal import Context, Decimal, ROUND_HALF_EVEN
from fractions import Fraction as F
from pathlib import Path

import mpmath as mp
import numpy as np
import numpy_financial as npf
import pyxirr
import QuantLib as ql

HERE = Path(__file__).parent
WAYS = ["HalfUp", "HalfEven", "HalfDown", "Up", "Down", "Ceiling", "Floor"]
mp.mp.dps = 60


def write(name, lines):
    (HERE / name).write_text("\n".join(lines) + "\n")
    print(name, len(lines))


def rounded(x, way, to=1):
    """To a multiple of `to`, from the definition of each way."""
    x = F(x) / to
    low = x.numerator // x.denominator
    rest = x - low
    if rest == 0:
        n = low
    elif way == "Floor":
        n = low
    elif way == "Ceiling":
        n = low + 1
    elif way == "Down":
        n = low if x > 0 else low + 1
    elif way == "Up":
        n = low + 1 if x > 0 else low
    elif rest != F(1, 2):
        n = low + (rest > F(1, 2))
    elif way == "HalfEven":
        n = low + low % 2
    elif way == "HalfUp":
        n = low + 1 if x > 0 else low
    else:
        n = low if x > 0 else low + 1
    return n * to


def text(x):
    return f"{x:f}"


def add_months(day, months, on):
    all_ = day.year * 12 + day.month - 1 + months
    year, month = divmod(all_, 12)
    last = (dt.date(year + (month == 11), (month + 1) % 12 + 1, 1) - dt.timedelta(1)).day
    return dt.date(year, month + 1, min(on, last))


def some_day(r, first=1995, last=2035):
    a, b = dt.date(first, 1, 1).toordinal(), dt.date(last, 12, 31).toordinal()
    day = dt.date.fromordinal(r.randrange(a, b))
    if r.random() < 0.3:  # ends of months are where conventions differ
        day = add_months(day, 0, 31)
    if r.random() < 0.1:
        day = add_months(day.replace(month=2, day=1), 0, 31)
    return day


# --- numbers -------------------------------------------------------------------------------------


def numbers():
    r = random.Random(1)
    exact = Context(prec=400)
    c38 = Context(prec=38, rounding=ROUND_HALF_EVEN, Emin=-(10**9), Emax=10**9)
    out = []

    def border():
        """One more or less than a power of ten, with a little more, so that a digit comes or goes."""
        n = Decimal(10) ** r.randrange(-3, 40) + r.choice([-1, 0, 1]) * Decimal(10) ** r.randrange(-3, 4)
        return str(c38.plus(n * r.choice([1, 1, -1]) or Decimal(1)))

    def number():
        if r.random() < 0.3:
            return border()
        n = r.choice([1, 3, 8, 17, 19, 20, 30, 37, 38])
        sign = "-" if r.random() < 0.3 else ""
        return f"{sign}{r.randrange(10 ** (n - 1), 10 ** n)}e{r.randrange(-45, 12)}"

    # A digit fewer because of something 39 places below.
    edges = [("+", "1e31", "-6.3009362404122936697056809014239125021E-8"), ("-", "1e38", "0.65927001993126959846157354343454928849")]
    for k in range(1000):
        op, a, b = edges[k] if k < len(edges) else (r.choice("+-*/"), number(), number())
        do = {"+": exact.add, "-": exact.subtract, "*": exact.multiply, "/": exact.divide}[op]
        out.append(f"{op} {a} {b} {text(c38.plus(do(Decimal(a), Decimal(b))))}")
    for _ in range(1000):
        way = r.choice(WAYS)
        # Many exactly in the middle, or on the spot.
        n = Decimal(r.randrange(-(10**6), 10**6)) / r.choice([1, 2, 4, 8, 10, 100, 1000])
        to = r.choice([1, 1, 5, 10, 25, 100])
        out.append(f"money {way} {to} {text(n)} {rounded(F(n), way, to)}")
    write("numbers.txt", out)


# --- days ----------------------------------------------------------------------------------------


def days():
    r = random.Random(2)
    t = ql.Thirty360
    a = ql.ActualActual
    q = lambda d: ql.Date(d.day, d.month, d.year)
    simple = {
        "Act360": ql.Actual360(),
        "Act364": ql.Actual364(),
        "Act365": ql.Actual365Fixed(),
        "Act366": ql.Actual366(),
        "Act36525": ql.Actual36525(),
        "NoLeap": ql.Actual365Fixed(ql.Actual365Fixed.NoLeap),
        "ActActIsda": a(a.ISDA),
        "ActActAfb": a(a.Euro),
        "Thirty360": t(t.BondBasis),
        "Thirty360Us": t(t.USA),
        "Thirty360E": t(t.European),
        "Thirty365": ql.Thirty365(),
        "Whole": ql.OneDayCounter(),
    }
    out = []
    # The end of February, in and out of leap years, near and far.
    for x, y in [("2028-02-28", "2028-02-28"), ("1992-02-27", "1992-02-28"), ("2000-01-31", "2000-02-28"), ("2026-02-28", "2028-02-28"), ("2027-02-28", "2028-02-28"),
                 ("2027-02-27", "2028-02-28"), ("2028-02-28", "2028-02-29"), ("2028-02-28", "2029-02-28"), ("2028-02-29", "2029-02-28"), ("2024-02-28", "2028-02-28"),
                 ("2024-02-29", "2028-02-29"), ("2023-02-28", "2028-02-29"), ("2024-02-28", "2030-02-28"), ("2024-02-29", "2030-02-28"), ("2024-03-01", "2030-02-28")]:
        x, y = dt.date.fromisoformat(x), dt.date.fromisoformat(y)
        for name, how in simple.items():
            out.append(f"{name} {x} {y} {how.dayCount(q(x), q(y))} {how.yearFraction(q(x), q(y))!r}")
    for _ in range(120):
        x, y = some_day(r), some_day(r)
        if r.random() < 0.6:
            y = x + dt.timedelta(r.randrange(0, 800))
        if y < x:
            x, y = y, x
        for name, how in simple.items():
            out.append(f"{name} {x} {y} {how.dayCount(q(x), q(y))} {how.yearFraction(q(x), q(y))!r}")
        end = y if r.random() < 0.5 else y + dt.timedelta(r.randrange(1, 999))
        how = t(t.ISDA, q(end))
        out.append(f"Thirty360EIsda:{end} {x} {y} {how.dayCount(q(x), q(y))} {how.yearFraction(q(x), q(y))!r}")
        # By its own words: the 31st at the end is the 1st of the next month.
        z = y + dt.timedelta(1) if y.day == 31 else y
        n = 360 * (z.year - x.year) + 30 * (z.month - x.month) + z.day - min(x.day, 30)
        out.append(f"Thirty360EPlus {x} {y} {n} {n / 360!r}")
        # ACT/365L day by day.
        for yearly in (0, 1):
            leap = lambda n: n % 4 == 0 and (n % 100 != 0 or n % 400 == 0)
            has = any((x + dt.timedelta(k)).strftime("%m%d") == "0229" for k in range(1, (y - x).days + 1))
            year = 366 if (has if yearly else leap(y.year)) else 365
            out.append(f"Act365L:{yearly} {x} {y} {(y - x).days} {(y - x).days / year!r}")
        holidays = sorted({some_day(r, x.year, y.year) for _ in range(20)})
        n = int(np.busday_count(x, y, holidays=holidays))
        out.append(f"Business:{','.join(map(str, holidays))} {x} {y} {n} {n / 252!r}")
        # Coupon periods: each day is worth 1 / (length of its period × periods a year).
        months = r.choice([1, 3, 6, 12])
        coupon = some_day(r)
        on = r.choice([coupon.day, 31]) if coupon == add_months(coupon, 0, 31) else coupon.day
        near = x + dt.timedelta(r.randrange(0, 900))
        n = -60 * 12 // months
        starts = [add_months(coupon, k * months, on) for k in range(n, -n)]
        part, day = F(0), x
        for b, e in zip(starts, starts[1:]):
            inside = (min(e, near) - max(b, x)).days
            if inside > 0:
                part += F(inside * months, (e - b).days * 12)
        out.append(f"ActActIcma:{coupon}:{months}:{on} {x} {near} {(near - x).days} {float(part)!r}")
    write("days.txt", out)


# --- rates ---------------------------------------------------------------------------------------


def fixed(x, digits):
    """An mpf rounded half to even to so many digits behind the point."""
    n = mp.nint(x * mp.mpf(10) ** digits)
    return text(Decimal(int(n)).scaleb(-digits))


def converts():
    r = random.Random(3)
    e = mp.mpf(1)
    grow = {
        "Effective": lambda x, n: 1 + x,
        "Nominal": lambda x, n: (1 + x / n) ** n,
        "Periodic": lambda x, n: (1 + x) ** n,
        "Continuous": lambda x, n: mp.exp(x),
        "Simple": lambda x, n: (1 + x * n) ** (e / n),
        "Discount": lambda x, n: (1 / (1 - x * n)) ** (e / n),
    }
    back = {
        "Effective": lambda g, n: g - 1,
        "Nominal": lambda g, n: (g ** (e / n) - 1) * n,
        "Periodic": lambda g, n: g ** (e / n) - 1,
        "Continuous": lambda g, n: mp.log(g),
        "Simple": lambda g, n: (g**n - 1) / n,
        "Discount": lambda g, n: (1 - 1 / g**n) / n,
    }
    out = []
    for _ in range(400):
        rate = Decimal(r.randrange(-9000, 30000)).scaleb(-5)
        names = [r.choice(list(grow)) for _ in range(2)]
        ns = [
            r.choice(["0.25", "0.5", "1", "2", "2.75"]) if k in ("Simple", "Discount") else str(r.choice([1, 2, 4, 12, 52, 365]))
            for k in names
        ]
        g = grow[names[0]](mp.mpf(str(rate)), mp.mpf(ns[0]))
        if isinstance(g, mp.mpc) or g <= 0:
            continue
        x = back[names[1]](g, mp.mpf(ns[1]))
        if abs(x) > 10**17:  # with 20 digits behind the point it has no room
            continue
        out.append(f"{rate} {names[0]} {ns[0]} {names[1]} {ns[1]} {fixed(x, 20)}")
    write("converts.txt", out)


def annuities():
    r = random.Random(4)
    out = []
    for _ in range(300):
        rate = Decimal(r.choice([0, 25, 50, 417, 1000, -30, 12345])).scaleb(-5) + Decimal(r.randrange(0, 99)).scaleb(-7)
        n = r.choice([1, 2, 12, 36, 120, 360])
        first = r.random() < 0.5
        pay, pv, fv = (r.randrange(-(10**7), 10**7) for _ in range(3))
        x = mp.mpf(str(rate))
        f = (1 + x) ** n
        a = (n if x == 0 else (f - 1) / x) * ((1 + x) if first else 1)
        got = [-(pv * f + pay * a), -(pay * a + fv) / f, -(pv * f + fv) / a]
        lib = [
            npf.fv(float(rate), n, pay, pv, when=int(first)),
            npf.pv(float(rate), n, pay, fv, when=int(first)),
            npf.pmt(float(rate), n, pv, fv, when=int(first)),
        ]
        for one, two in zip(got, lib):  # two ways that have to agree
            assert abs(one - two) <= 1e-6 * max(1, abs(one)), (one, two)
        out.append(f"{rate} {n} {pay} {pv} {fv} {int(first)} " + " ".join(str(int(mp.nint(g))) for g in got))
    write("annuities.txt", out)


def irrs():
    """All roots between -0.9999 and 10000 by the roots of the polynomial, checked with pyxirr where it finds one."""
    r = random.Random(5)
    out = []
    while len(out) < 300:
        n = r.choice([2, 3, 4, 5, 8, 12, 20])
        if r.random() < 0.4:
            flows = [-r.randrange(10**4, 10**8)] + [r.randrange(0, 10**7) for _ in range(n - 1)]
        elif r.random() < 0.3:  # built from known rates, so that there are several
            poly = [r.choice([-1, 1]) * 10**6]
            for _ in range(min(n - 1, 5)):
                g = 1 + F(r.randrange(-60, 200), 100)
                poly = [a + b for a, b in zip(poly + [0], [0] + [-g * c for c in poly])]
            flows = [int(c) for c in poly]
            if any(F(int(c)) != c for c in poly):
                flows = [int(c * 100**5) for c in poly]
                if max(map(abs, flows)) > 9 * 10**18:
                    continue
        else:
            flows = [r.randrange(-(10**7), 10**7) for _ in range(n)]
        while flows and flows[-1] == 0:
            flows.pop()
        if len(flows) < 2:
            continue
        # x = 1 + rate: flows[0] x^n + ... + flows[n]
        while flows[0] == 0:
            flows.pop(0)
        try:
            roots = mp.polyroots([mp.mpf(f) for f in flows], maxsteps=500, extraprec=400)
        except mp.NoConvergence:
            continue
        real = sorted(mp.re(x) - 1 for x in roots if abs(mp.im(x)) < mp.mpf(10) ** -25)
        real = [x for x in real if -0.9999 < x < 10000]
        if any(b - a < 1e-5 for a, b in zip(real, real[1:])) or any(
            0 < abs(mp.im(x)) < 1e-4 for x in roots if mp.re(x) > 0
        ):
            continue  # as good as double: tested by hand
        lib = pyxirr.irr([float(f) for f in flows], silent=True)
        if lib is not None and len(real) == 1:
            assert abs(lib - float(real[0])) < 1e-6 * (1 + abs(lib)), (flows, lib, real)
        out.append(f"{','.join(map(str, flows))} {','.join(fixed(x, 15) for x in real) or '-'}")
    write("irrs.txt", out)


def xirrs():
    r = random.Random(6)
    out = []
    while len(out) < 200:
        start = some_day(r, 2000, 2025)
        n = r.choice([2, 5, 12, 40])
        flows = [(start, -r.randrange(10**5, 10**8))]
        for _ in range(n - 1):
            flows.append((start + dt.timedelta(r.randrange(1, 3000)), r.randrange(1, 10**7)))
        base = mp.mpf(1)
        f = lambda x: mp.fsum(a / (1 + x) ** (mp.mpf((d - start).days) / 365) for d, a in flows)
        lib = pyxirr.xirr([d for d, _ in flows], [float(a) for _, a in flows], silent=True)
        if lib is None or not -0.99 < lib < 100:
            continue
        x = mp.findroot(f, (lib - 1e-6, lib + 1e-6), tol=1e-40, maxsteps=200)
        assert abs(x - lib) < 1e-6 * (1 + abs(lib))
        r.shuffle(flows)
        out.append(";".join(f"{d}:{a}" for d, a in flows) + " " + fixed(x, 15))
    write("xirrs.txt", out)


# --- loans ---------------------------------------------------------------------------------------


class Loan:
    """A plan reckoned with fractions, one period after the other; the instalment is found by trying 0 and 1."""

    def __init__(self, r):
        self.r = r
        self.kind = r.choice(["Exact", "Standard", "Principal", "Interest", "EndSimple", "EndCompound", "Given"])
        self.start = some_day(r, 2015, 2030)
        self.months = r.choice([1, 1, 1, 3, 12])
        self.count = r.choice([1, 2, 6, 12, 24, 60])
        self.lent = r.choice([r.randrange(10**4, 10**7), 10**6, 1200000])
        whole = add_months(self.start, self.months, self.start.day)
        self.first = whole if r.random() < 0.5 else self.start + dt.timedelta(r.randrange(5, 80))
        self.on = self.start.day if self.first == whole else self.first.day
        self.rates = [(self.start - dt.timedelta(r.randrange(0, 50)), F(r.randrange(0, 1500), 10**4))]
        self.when, self.then = r.choice(["Day", "Next"]), r.choice(["Instalment", "Term", "Last"])
        if r.random() < 0.4:
            day = self.start
            for _ in range(r.randrange(1, 4)):
                day += dt.timedelta(r.randrange(20, 400))
                self.rates.append((day, F(r.randrange(0, 1500), 10**4)))
        self.by = r.choice(["PeriodsWhole", "PeriodsShare", "PeriodsDays", "Days"])
        self.days = r.choice([360, 365])
        self.balloon = r.choice([0, 0, self.lent // 3]) if self.kind in ("Exact", "Standard", "Principal") else 0
        self.pauses = []
        if self.count > 6 and self.kind not in ("EndSimple", "EndCompound") and r.random() < 0.4:
            a = r.choice([1, 1, 3])
            self.pauses = [(a, a + r.randrange(0, 3), r.choice(["Paid", "Added", "Later", "Free"]))]
        self.early = []
        if self.count > 2 and r.random() < 0.4:
            day = self.start
            for _ in range(r.randrange(1, 3)):
                day += dt.timedelta(r.randrange(1, 150))
                what = r.choice(["Principal", "Payment", "Lent", "Lent", "All"])
                self.early.append((day, what, r.randrange(1, self.lent // 4), r.choice(["Instalment", "Term", "Last"])))
                if what == "All":
                    break
        self.ways = (r.choice(WAYS), r.choice([1, 1, 1, 5]), r.choice(WAYS), r.choice([1, 1, 1, 100]))
        self.given = self.lent // self.count + self.lent // 20 + 1
        if self.kind == "Given":
            for one in ("then",):
                if self.then == "Instalment":
                    self.then = "Term"
            self.early = [(d, w, a, "Term" if t == "Instalment" else t) for d, w, a, t in self.early]

    def line(self):
        rates = ",".join(f"{d}:{float(x)}" for d, x in self.rates)
        pauses = ",".join(f"{a}:{b}:{c}" for a, b, c in self.pauses) or "-"
        early = ",".join(f"{a}:{b}:{c}:{d}" for a, b, c, d in self.early) or "-"
        return " ".join(
            map(
                str,
                [self.kind, self.lent, self.start, self.first, self.months, self.on, self.count, rates, self.when,
                 self.then, self.by, self.days, self.balloon, pauses, early, *self.ways, self.given],
            )
        )

    def due(self, k):
        return self.start if k < 0 else add_months(self.first, k * self.months, self.on)

    def rate(self, day):
        return [x for d, x in self.rates if d <= day][-1]

    def pause(self, k):
        return next((c for a, b, c in self.pauses if a <= k + 1 <= b), None)

    def part(self, k, a, b):
        """The part of a year from a to b within the period k."""
        x, y = self.due(k - 1), self.due(k)
        whole = k > 0 or add_months(self.first, -self.months, self.on) == self.start
        if self.by == "Days" or self.by == "PeriodsDays" and (not whole or (a, b) != (x, y)):
            return F((b - a).days, self.days)
        if self.by == "PeriodsShare" and not whole:
            # Back from the first instalment, each day is its part of the period it is in.
            all_, end, n = F(0), self.first, 0
            while end > a:
                n += 1
                start = add_months(self.first, -n * self.months, self.on)
                inside = (min(b, end) - max(a, start)).days
                all_ += F(max(inside, 0), (end - start).days) * F(self.months, 12)
                end = start
            return all_
        return F((b - a).days, (y - x).days) * F(self.months, 12)

    def end(self, k, last, rate, open_, paid):
        """What is left before the last instalment is paid if `paid` is paid each time: nothing rounded, the same rate."""
        balance = F(self.balance)
        for j in range(k, last):
            interest = open_ if j == k else balance * rate * self.part(j, self.due(j - 1), self.due(j))
            what = self.pause(j)
            if what in (None, "Added"):
                balance += interest
            if what is None and j < last - 1:
                balance -= paid
        return balance

    def level(self, k, last, rate, open_):
        rows = [j for j in range(k, last) if self.pause(j) is None]
        if self.kind == "Exact":
            nought, one = (self.end(k, last, rate, open_, p) for p in (0, 1))
            # nought - (nought - one) × p = p + balloon
            x = (nought - self.balloon) / (1 + nought - one)
        else:
            balance, j = F(self.balance), k
            while self.pause(j) is not None:
                if self.pause(j) == "Added":
                    balance += open_ if j == k else balance * rate * self.part(j, self.due(j - 1), self.due(j))
                j += 1
            n = len(rows)
            i = rate * self.months / 12
            if self.kind == "Principal" or i == 0:
                x = (balance - self.balloon) / n
            else:
                x = (balance - self.balloon / (1 + i) ** n) * i / (1 - (1 + i) ** -n)
        return rounded(x, self.ways[2], self.ways[3])

    def needs(self, k, rate, open_, level):
        """How many instalments there will be with this one."""
        balance, j = F(self.balance), k
        while True:
            interest = open_ if j == k else balance * rate * self.part(j, self.due(j - 1), self.due(j))
            what, before = self.pause(j), balance
            if what in (None, "Added") and self.kind != "Principal":
                balance += interest
            if what is None:
                balance -= level
                if balance <= self.balloon:
                    return j + 1
            j += 1
            if j > 3000:
                return None

    def rows(self):
        self.balance, waiting, out = self.lent, 0, []
        last, level, with_ = self.count, None, None
        early, k, grown = list(self.early), 0, False
        r_i = lambda x: rounded(x, self.ways[0], self.ways[1])
        levels = self.kind in ("Exact", "Standard", "Principal", "Given")

        def anew(then, k, rate, open_):
            nonlocal last, level
            if not levels:
                return
            if then == "Term":
                last = None
            elif then == "Instalment":
                if self.kind == "Given":
                    level = self.given
                    return
                if last is None:
                    last = self.needs(k, rate, open_, level)
                    if last is None:
                        raise ValueError
                level = self.level(k, last, rate, open_)

        while True:
            a, b = self.due(k - 1), self.due(k)
            rate = self.rate(a)
            whole = lambda: self.balance * rate * self.part(k, a, b)
            # What a pause added is spread over the instalments after it.
            spread = grown and self.kind in ("Standard", "Principal") and last is not None and self.pause(k) is None
            if with_ is None or spread:
                grown = False
                anew("Instalment", k, rate, whole())
            elif with_ != rate:
                anew(self.then, k, rate, whole())
            with_ = rate
            open_, day, free = F(0), a, self.pause(k) == "Free"
            # Every day by itself: what is repaid, then the interest until the next day.
            cuts = {d for d, *_ in early if a < d < b}
            if self.when == "Day":
                cuts |= {d for d, _ in self.rates if a < d < b}
            cuts = sorted(cuts | {a, b})
            for x, y in zip(cuts, cuts[1:]):
                now = self.rate(x) if self.when == "Day" else rate
                while early and early[0][0] == x:
                    _, what, amount, then = early.pop(0)
                    so_far = r_i(open_)
                    owed = so_far + waiting
                    if what == "All":
                        pay, principal = self.balance + owed, self.balance
                    elif what == "Lent":
                        pay, principal = -amount, -amount
                    elif what == "Payment":
                        pay, principal = amount, amount - owed
                    else:
                        pay, principal = amount, amount
                    if principal < 0 and what != "Lent" or principal > self.balance:
                        raise ValueError
                    self.balance -= principal
                    self.balloon = min(self.balloon, self.balance)
                    if what in ("Payment", "All"):
                        open_, waiting = F(0), 0
                    out.append(("Lent" if what == "Lent" else "Early", x, so_far if what in ("Payment", "All") else 0, pay, principal, self.balance, waiting, 0 if what in ("Payment", "All") else so_far))
                    if self.balance == 0 and waiting == 0 and open_ == 0:
                        return self.finish(out, early)
                    if self.balance:
                        anew(then, k, now, open_ + self.balance * now * self.part(k, x, b))
                if not free:
                    open_ += self.balance * now * self.part(k, x, y)
            interest = r_i(open_)
            owed = interest + waiting
            what = self.pause(k) if self.balance else None
            ends = last == k + 1 or self.balance == 0
            above = self.balance - self.balloon
            kind, pay, principal = "Instalment", 0, 0
            if what:
                kind = "Paused"
                if what == "Paid":
                    pay = interest
                elif what == "Added":
                    self.balance += interest
                    grown |= interest > 0
                elif what == "Later":
                    waiting = owed
            else:
                if not ends:
                    if self.kind in ("Exact", "Standard", "Given"):
                        principal = level - interest
                    elif self.kind == "Principal":
                        principal = level
                    if principal < 0 or levels and last is None and principal == 0:
                        raise ValueError
                    if last is None and principal >= above:
                        ends = True
                    principal = min(principal, above)
                if ends:
                    principal = self.balance
                if self.kind == "EndSimple" and not ends:
                    waiting = owed
                elif self.kind == "EndCompound" and not ends:
                    self.balance += interest
                else:
                    pay, waiting = principal + owed, 0
                self.balance -= principal
            out.append((kind, b, interest, pay, principal, self.balance, waiting, 0))
            if ends or self.balance == 0 and waiting == 0:
                return self.finish(out, early)
            k += 1
            if k > 3000:
                raise ValueError

    @staticmethod
    def finish(out, early):
        if early:
            raise ValueError
        return out


def loans():
    r = random.Random(7)
    out, kinds = [], {}
    while len(out) < 700:
        loan = Loan(r)
        line = loan.line()
        try:
            rows = ";".join(":".join(map(str, row)) for row in loan.rows())
        except ValueError:
            if sum(" ! " in o for o in out) > 60:
                continue
            rows = "!"
        if len(rows) > 3500:
            continue
        kinds[loan.kind] = kinds.get(loan.kind, 0) + 1
        out.append(f"{line} = {rows}" if rows != "!" else f"{line} ! ")
    print(kinds)
    write("loans.txt", out)


# --- late payment --------------------------------------------------------------------------------


def lates():
    """Every day by itself."""
    r = random.Random(8)
    out = []
    for _ in range(300):
        start = some_day(r, 2018, 2026)
        parts = ["Costs", "Late", "Interest", "Principal"]
        claims = [
            (start + dt.timedelta(r.randrange(0, 200)), r.choice([p for p in parts if p != "Late"]), r.randrange(100, 10**6), r.random() < 0.7)
            for _ in range(r.randrange(1, 6))
        ]
        items = list(range(len(claims))) if r.random() < 0.5 else [r.randrange(0, 3) for _ in claims]
        until = start + dt.timedelta(r.randrange(100, 600))
        paid = sorted((start + dt.timedelta(r.randrange(0, (until - start).days)), r.randrange(100, 10**6)) for _ in range(r.randrange(0, 5)))
        by_date = r.random() < 0.5
        if by_date:
            day, rates = start - dt.timedelta(9), []
            for _ in range(r.randrange(1, 4)):
                rates.append((day, F(r.randrange(0, 2000), 10**4)))
                day += dt.timedelta(r.randrange(1, 200))
        else:
            after, rates = 0, []
            for _ in range(r.randrange(1, 4)):
                rates.append((after, F(r.randrange(0, 2000), 10**4)))
                after += r.randrange(1, 90)
        grace, from_due = r.choice([0, 0, 3, 10]), r.random() < 0.5
        compound = sorted({start + dt.timedelta(r.randrange(0, 600)) for _ in range(r.choice([0, 0, 1, 3]))})
        limit = r.choice(["-", "-", "share:0.05", "amount:2000"])
        fee = r.choice(["-", "amount:4000:0", "share:0:0.05", "more:4000:0.05", "less:4000:0.05"])
        order = parts[:]
        r.shuffle(order)
        oldest = r.random() < 0.5
        way = r.choice(WAYS)
        isda = r.random() < 0.5
        n = len(claims)
        left, exact, charged = [c[2] for c in claims], [F(0)] * n, [0] * n
        late_paid, fees, fees_paid, base2 = [0] * n, [0] * n, [0] * n, [0] * n
        uses, over = [], []
        since = [[] for _ in claims]  # days in the time of grace that may still count
        by_age = sorted(range(n), key=lambda i: claims[i][0])
        ages = [items[i] for i in by_age]
        together = [sum(c[2] for c, j in zip(claims, items) if j == items[i]) for i in range(n)]
        with_fee = {}
        waiting = list(paid)
        day = min(c[0] for c in claims + [(start,)])
        while day <= until:
            for i in by_age:
                due, _, _, bears = claims[i]
                amount = together[i]
                gone = (day - due).days
                if gone <= 0:
                    continue
                if left[i] == 0 and base2[i] == 0:
                    since[i] = []
                    continue
                rate = [x for d, x in rates if (d <= day if by_date else d < gone)][-1]
                leap = day.year % 4 == 0
                part = rate / ((366 if leap else 365) if isda else 360)
                if gone <= grace:
                    if from_due:
                        since[i].append(part)
                    continue
                if fee != "-":
                    what, fixed_, share = fee.split(":")
                    both = [int(fixed_), rounded(amount * F(share), way)]
                    if with_fee.setdefault(items[i], i) == i:
                        fees[i] = {"amount": both[0], "share": both[1], "more": max(both), "less": min(both)}[what]
                bearing = (left[i] if bears else 0) + base2[i]
                exact[i] += bearing * (part + sum(since[i]))
                since[i] = []
                most = {"-": None, "s": rounded(amount * F(1, 20), way), "a": 2000}[limit[0]]
                others = sum(c for j, c in enumerate(charged) if j != i and items[j] == items[i])
                charged[i] = rounded(exact[i], way) if most is None else max(charged[i], min(rounded(exact[i], way), most - others))
            if day in compound:
                base2 = [c - p for c, p in zip(charged, late_paid)]
            while waiting and waiting[0][0] == day:
                rest, no = waiting.pop(0)[1], len(over)
                pairs = [(i, p) for x in dict.fromkeys(ages) for p in order for i in by_age if items[i] == x] if oldest else [(i, p) for p in order for i in by_age]
                for i, p in pairs:
                    if claims[i][0] > day:
                        continue
                    used = 0
                    if p == "Late":
                        used = min(rest, charged[i] - late_paid[i])
                        late_paid[i] += used
                        base2[i] = min(base2[i], charged[i] - late_paid[i])
                    if p == "Costs":
                        used = min(rest, fees[i] - fees_paid[i])
                        fees_paid[i] += used
                    if p == claims[i][1]:
                        more = min(rest - used, left[i])
                        left[i] -= more
                        used += more
                    rest -= used
                    if used:
                        uses.append(f"{no}:{i}:{p}:{used}")
                over.append(rest)
            day += dt.timedelta(1)
        show = lambda xs: ",".join(map(str, xs)) or "-"
        out.append(
            " ".join(
                [
                    show(f"{d}:{p}:{a}:{int(b)}:{j}" for (d, p, a, b), j in zip(claims, items)),
                    show(f"{d}:{a}" for d, a in paid),
                    str(until),
                    ("date=" if by_date else "days=") + show(f"{d}:{float(x)}" for d, x in rates),
                    "isda" if isda else "360",
                    f"{'due' if from_due else 'end'}:{grace}",
                    show(compound), limit, fee, show(order), "oldest" if oldest else "parts", way,
                    show(f"{a}:{f - g}:{c - p}:{c}" for a, f, g, c, p in zip(left, fees, fees_paid, charged, late_paid)),
                    show(uses), show(over),
                ]
            )
        )
    write("lates.txt", out)


# --- stock ---------------------------------------------------------------------------------------


def stocks():
    r = random.Random(9)
    out = []
    while len(out) < 200:
        method = r.choice(["First", "Last", "Moving", "Period"])
        digits = r.choice(["-", "0", "2"]) if method in ("Moving", "Period") else "-"
        way = r.choice(WAYS)
        moves, there = [], F(0)
        opening = [(r.randrange(1, 90), r.randrange(0, 90000)) for _ in range(r.randrange(0, 3))]
        there = sum(q for q, _ in opening)
        for _ in range(r.randrange(1, 12)):
            if there and r.random() < 0.6:
                q = there if r.random() < 0.2 else r.randrange(1, there + 1)
                moves.append((-q, 0))
            else:
                q = r.randrange(1, 90)
                moves.append((q, r.randrange(0, 90000)))
            there += moves[-1][0]
        cent = lambda x: rounded(x, way)
        unit = lambda c, q: F(c, q) if digits == "-" else F(rounded(F(c, q) * 10 ** int(digits), "HalfUp"), 10 ** int(digits))
        costs = []
        if method in ("First", "Last"):
            top = 0 if method == "First" else -1
            layers = [[q, c, F(c, q)] for q, c in opening]
            for q, c in moves:
                if q > 0:
                    layers.append([q, c, F(c, q)])
                    costs.append(c)
                    continue
                cost, q = 0, -q
                while q:
                    layer = layers[top]
                    part = min(q, layer[0])
                    one = layer[1] if part == layer[0] else min(layer[1], cent(part * layer[2]))
                    layer[0] -= part
                    layer[1] -= one
                    q -= part
                    cost += one
                    if not layer[0]:
                        layers.pop(top)
                costs.append(cost)
            value = sum(c for _, c, _ in layers)
        else:
            q0, c0 = sum(q for q, _ in opening), sum(c for _, c in opening)
            if method == "Period":  # as if all had come in before anything went out
                q0 += sum(q for q, _ in moves if q > 0)
                c0 += sum(c for q, c in moves if q > 0)
            u = unit(c0, q0) if q0 else 0
            for q, c in moves:
                if q > 0:
                    if method == "Moving":
                        q0, c0 = q0 + q, c0 + c
                        u = unit(c0, q0)
                    costs.append(c)
                else:
                    cost = c0 if -q == q0 else min(c0, cent(-q * u))
                    q0, c0 = q0 + q, c0 - cost
                    costs.append(cost)
            value = c0
        show = lambda xs: ",".join(map(str, xs)) or "-"
        out.append(
            f"{method} {digits} {way} {show(f'{q}:{c}' for q, c in opening)} {show(f'{q}:{c}' for q, c in moves)} "
            f"{show(costs)} {there} {value}"
        )
    write("stocks.txt", out)


# --- assets --------------------------------------------------------------------------------------


def assets():
    """The book value as a line with corners, looked at on the last day of each month."""
    r = random.Random(10)
    out = []
    while len(out) < 400:
        cost = r.randrange(1000, 10**7)
        residual = r.choice([0, 0, cost // 20, r.randrange(0, cost // 2)])
        start = some_day(r, 2020, 2030)
        years_ = r.choice([1, 2, 3, 5, 10])
        life = years_ * 12
        method = r.choice(["Straight", "Declining", "Declining", "Digits"])
        factor = r.choice(["1", "1.5", "2"]) if method == "Declining" else "-"
        pace = r.choice(["Year", "Month", "Business:1", "Business:4"]) if method == "Declining" else "-"
        then = r.choice(["Straight", "Rest", "Stays", "Months:12", "Months:18", "Months:24"]) if method == "Declining" else "-"
        rising = method == "Digits" and r.random() < 0.3
        first = r.choice(["Same", "Next", "UpTo:15", "Days", "Half", "MiddleOfYear:1", "MiddleOfYear:7", "MiddleOfQuarter:1"])
        exact, way = r.random() < 0.5, r.choice(WAYS)
        # The first month and how much of it counts.
        month, share = start.replace(day=1), F(1)
        long = (add_months(month, 1, 1) - month).days
        name, _, more = first.partition(":")
        if name == "Next" or name == "UpTo" and start.day > int(more):
            month = add_months(month, 1, 1)
        elif name == "Days":
            share = F(long - start.day + 1, long)
        elif name == "Half":
            share = F(1, 2)
        elif name.startswith("Middle"):
            # The year, or its quarter, by its first day; the middle is half as many months later.
            begin = month
            while (begin.month - int(more)) % (12 if name == "MiddleOfYear" else 3):
                begin = add_months(begin, -1, 1)
            if name == "MiddleOfYear":
                month = add_months(begin, 6, 1)
            else:
                month, share = add_months(begin, 1, 1), F(1, 2)
        changes = []
        if method != "Digits" and r.random() < 0.4:
            at = 0
            for _ in range(r.randrange(1, 3)):
                at += r.randrange(1, 14) if at == 0 or r.random() < 0.7 else 0
                what = r.choice(["Life", "Value", "Added"])
                changes.append((at, what, r.randrange(1, cost // 3 + 2), r.randrange(6, 60), r.randrange(0, cost // 8 + 1)))
        sale = None
        if r.random() < 0.4:
            d = start + dt.timedelta(r.randrange(0, 900))
            last = r.choice(["Whole", "None", "Days", "Half"])
            # Two halves, or some days of days, within one month: it has its own test.
            if (d.year, d.month) != (start.year, start.month) and d >= month:
                sale = (d, last)

        # Amounts lost in each month.
        book, shown, origin, rows = F(cost), cost, cost, []
        left, rest, total_life = F(life), F(residual), F(life)
        rate = F(factor) / life if method == "Declining" else 0
        gone, until, pace_now, linear = F(0), F(0), F(0), False
        todo, at, ok = list(changes), 0, True
        while True:
            now = add_months(month, at, 1)
            if sale and (now.year, now.month) > (sale[0].year, sale[0].month):
                break
            changed = 0
            while todo and todo[0][0] == at:
                _, what, amount, months, remains = todo.pop(0)
                before = shown
                if what == "Life":
                    left, gone, total_life, rest = F(months), F(0), F(months), F(remains)
                    rate, linear = (F(factor) / months if method == "Declining" else 0), False
                elif what == "Value":
                    shown = amount
                else:
                    shown += amount
                book, origin, until = F(shown), shown, F(0)
                rest = min(rest, book)
                changed += shown - before
            if left == 0:
                if changed:
                    ok = False  # nothing is depreciated any more; its own test
                break
            room = share if at == 0 else F(1)
            if sale and (now.year, now.month) == (sale[0].year, sale[0].month):
                days = (add_months(now, 1, 1) - now).days
                if sale[1] == "None":
                    room = F(0)
                elif sale[1] == "Days":
                    room = max(F(0), F(sale[0].day, days) - (1 - room))
                elif sale[1] == "Half":
                    room = max(F(0), F(1, 2) - (1 - room))
            lost = F(0)
            while room > 0 and left > 0:
                if until == 0:  # a corner
                    if method == "Straight":
                        pace_now, until = (book - rest) / left, left
                    elif method == "Digits":
                        n = total_life // 12
                        k = gone // 12
                        digit = k + 1 if rising else n - k
                        pace_now, until = F(cost - residual) * digit / (n * (n + 1) // 2) / 12, 12 - gone % 12
                        if not exact:
                            open_ = sum((j + 1 if rising else n - j) for j in range(k, n))
                            pace_now = (book - rest) * digit / open_ / 12
                    else:
                        if pace == "Year":
                            until = 12 - gone % 12
                        elif pace == "Month":
                            until = room
                        else:
                            until = room + (int(pace[9:]) - now.month - 1) % 12
                        if then.startswith("Months") and left > int(then[7:]):
                            until = min(until, left - int(then[7:]))  # from that very month on
                        own, even = book * rate, (book - rest) / left
                        if then == "Straight" and even >= own:
                            linear = True
                        if then.startswith("Months") and left <= int(then[7:]):
                            linear = True
                        if then == "Rest" and left <= until:
                            linear = True
                        pace_now = even if linear else own
                step = min(room, until, left)
                one = min(pace_now * step, book - rest)
                lost += one
                book -= one
                left -= step
                gone += step
                until -= step
                room -= step
            if left == 0 and then != "Stays":
                after = int(rest)
            elif exact:
                after = max(origin - rounded(origin - book, way), int(rest))
            else:
                after = max(shown - rounded(lost, way), int(rest))
                book = F(after)
            rows.append((now, changed, shown - after, after))
            shown = after
            at += 1
        if todo or not ok:
            continue
        show = lambda xs: ";".join(":".join(map(str, x)) for x in xs) or "-"
        out.append(
            f"{cost} {residual} {start} {method} {life} {factor} {pace} {then} {int(rising)} {first} "
            f"{show([(add_months(month, a, 1), b, c, d, e) for a, b, c, d, e in changes])} "
            f"{f'{sale[0]}:{sale[1]}' if sale else '-'} {int(exact)} {way} {show([(str(a)[:7], b, c, d) for a, b, c, d in rows])}"
        )
    write("assets.txt", out + by_days())


def by_days():
    """Every day by itself, each losing the same."""
    r = random.Random(12)
    out = []
    while len(out) < 200:
        cost, residual = r.randrange(10**4, 10**7), r.choice([0, 500])
        start, life = some_day(r, 2020, 2030), r.choice([1, 5, 12, 36, 60])
        first = r.choice(["Same", "Next", "UpTo:15", "Days"])
        exact, way = r.random() < 0.5, r.choice(WAYS)
        begin = start if first == "Days" else start.replace(day=1)
        if first == "Next" or first == "UpTo:15" and start.day > 15:
            begin = add_months(begin, 1, 1)
        month = begin.replace(day=1)
        end = add_months(begin, life, begin.day)
        change = None
        if life > 5 and r.random() < 0.5:
            change = (r.randrange(1, life), r.choice(["Life", "Value", "Added"]), r.randrange(1, cost // 4), r.randrange(3, 40), 0)
        sale = None
        if r.random() < 0.4:
            d = begin + dt.timedelta(r.randrange(0, (end - begin).days))
            sale = (d, r.choice(["Whole", "None", "Days"]))
        shown, book, rows, k, origin = cost, F(cost), [], 0, cost
        while True:
            now, then = add_months(month, k, 1), add_months(month, k + 1, 1)
            changed = 0
            if change and change[0] == k:
                before = shown
                if change[1] == "Life":
                    end = add_months(now, change[3], 1)
                elif change[1] == "Value":
                    shown = change[2]
                else:
                    shown += change[2]
                changed, book, origin = shown - before, F(shown), shown
            rest = min(change[4] if change and change[1] == "Life" and k >= change[0] else residual, origin)
            if now >= end:
                break
            stop = then
            if sale and sale[0] < then:
                stop = {"Whole": then, "None": now, "Days": sale[0] + dt.timedelta(1)}[sale[1]]
            days = sum(1 for i in range(31) if max(begin, now) <= now + dt.timedelta(i) < min(stop, end, then))
            lost = (book - rest) * days / (end - max(begin, now)).days
            book -= lost
            if stop >= end:
                after = int(rest)
            elif exact:
                after = max(origin - rounded(origin - book, way), int(rest))
            else:
                after = max(shown - rounded(lost, way), int(rest))
                book = F(after)
            rows.append((now, changed, shown - after, after))
            shown = after
            k += 1
            if sale and sale[0] < then:
                break
        if change and k <= change[0]:
            continue  # sold before
        show = lambda xs: ";".join(":".join(map(str, x)) for x in xs) or "-"
        out.append(
            f"{cost} {residual} {start} Days {life} - - - 0 {first} "
            f"{show([(add_months(month, change[0], 1), *change[1:])] if change else [])} "
            f"{f'{sale[0]}:{sale[1]}' if sale else '-'} {int(exact)} {way} {show([(str(a)[:7], b, c, d) for a, b, c, d in rows])}"
        )
    return out


def flats():
    """Flat rates with fractions, and how much is saved by repaying early."""
    r = random.Random(13)
    out = []
    while len(out) < 200:
        lent, n = r.randrange(10**4, 10**7), r.choice([1, 3, 12, 36])
        months, start = r.choice([1, 3]), dt.date(2026, r.randrange(1, 13), r.randrange(1, 29))
        rate, digits = F(r.randrange(0, 1500), 10**4), r.random() < 0.5
        kind, way = r.choice(["Exact", "Principal", "Interest"]), r.choice(WAYS)
        balloon = r.choice([0, lent // 4]) if kind != "Interest" else 0
        due = [add_months(start, k * months, start.day) for k in range(n + 1)]
        # The first period may be longer or shorter: a whole one all the same, or what it is of one, or by days.
        broken, whole = r.choice(["Whole", "Share", "Days"]), F(months, 12)
        due[0] += dt.timedelta(r.choice([0, 0, -20, 11, -r.randrange(1, 200)]))
        odd, first = (due[1] - due[0]).days, whole
        if broken == "Days" and due[0] != start:
            first = F(odd, 365)
        elif broken == "Share" and due[0] != start:
            first, end, k = F(0), due[1], 0
            while end > due[0]:
                k += 1
                begin = add_months(due[1], -k * months, start.day)
                first += F((end - max(begin, due[0])).days, (end - begin).days) * whole
                end = begin
        years_ = first + (n - 1) * whole
        total = lent * rate * years_
        shares = [F(n - k, n * (n + 1) // 2) if digits else (whole if k else first) / years_ for k in range(n)]
        out_early = due[0] + dt.timedelta(r.randrange(1, (due[-1] - due[0]).days)) if r.random() < 0.4 else None
        level = rounded((lent - balloon + (total if kind == "Exact" else 0)) / n, way) if kind != "Interest" else None
        balance, rows, so_far = lent, [], 0
        for k in range(n):
            if out_early and due[k] <= out_early < due[k + 1]:
                part = rounded(total * shares[k] * (out_early - due[k]).days / (due[k + 1] - due[k]).days, way)
                rows.append(("Early", out_early, part, balance + part, balance, 0))
                break
            interest = rounded(total, way) - so_far if k == n - 1 else rounded(total * shares[k], way)
            so_far += interest
            principal = balance if k == n - 1 else {"Exact": (level or 0) - interest, "Principal": level, "Interest": 0}[kind]
            if principal < 0:
                rows = None
                break
            principal = min(principal, balance if k == n - 1 else balance - balloon)
            balance -= principal
            rows.append(("Instalment", due[k + 1], interest, principal + interest, principal, balance))
            if balance == 0:
                break
        if rows is None:
            continue
        out.append(
            f"{kind} {lent} {due[0]} {due[1]} {start.day} {broken} {months} {n} {float(rate)} {'Digits' if digits else 'Even'} {balloon} "
            f"{out_early or '-'} {way} {';'.join(':'.join(map(str, x)) for x in rows)}"
        )
    write("flats.txt", out)


def small():
    """MIRR by numpy-financial, and days moved by QuantLib."""
    r = random.Random(14)
    out = []
    while len(out) < 100:
        flows = [r.randrange(-(10**6), 10**6) for _ in range(r.randrange(2, 20))]
        a, b = (Decimal(r.randrange(-500, 3000)).scaleb(-4) for _ in range(2))
        x = npf.mirr([float(f) for f in flows], float(a), float(b))
        if np.isnan(x):
            continue
        assert abs(x - pyxirr.mirr([float(f) for f in flows], float(a), float(b))) < 1e-9 * (1 + abs(x))
        out.append(f"mirr {','.join(map(str, flows))} {a} {b} {float(x)!r}")
    ways = {
        "Following": ql.Following,
        "ModifiedFollowing": ql.ModifiedFollowing,
        "Preceding": ql.Preceding,
        "ModifiedPreceding": ql.ModifiedPreceding,
    }
    q = lambda d: ql.Date(d.day, d.month, d.year)
    for _ in range(100):
        day = some_day(r)
        holidays = sorted({day + dt.timedelta(r.randrange(-6, 7)) for _ in range(r.randrange(1, 9))})
        calendar = ql.BespokeCalendar("")
        calendar.addWeekend(ql.Saturday)
        calendar.addWeekend(ql.Sunday)
        for holiday in holidays:
            calendar.addHoliday(q(holiday))
        for name, way in ways.items():
            d = calendar.adjust(q(day), way)
            out.append(f"roll {name} {','.join(map(str, holidays))} {day} {dt.date(d.year(), d.month(), d.dayOfMonth())}")
    write("small.txt", out)


# --- leases --------------------------------------------------------------------------------------


def leases():
    """The liability is at every moment what the payments still to come are worth: no table is gone through."""
    r = random.Random(11)
    out = []
    while len(out) < 300:
        start = dt.date(r.randrange(2020, 2030), r.randrange(1, 13), r.randrange(1, 29))
        months = r.choice([1, 1, 3, 12])
        year = 12 // months
        by = r.choice(["Nominal", "Effective", "Days"])
        advance, exact, way = r.random() < 0.5, r.random() < 0.5, r.choice(WAYS)
        pays = lambda n: [r.randrange(0, 10**6) if r.random() < 0.2 else 250000 for _ in range(n)]
        rate_ = lambda: F(r.randrange(0, 1200), 10**4)
        cost_ = lambda n: r.choice(["Even", "Straight:%d" % n, "Straight:%d" % (n + 3)])
        n = r.choice([2, 3, 12, 24, 60])
        now = dict(pays=pays(n), rate=rate_(), since=0)
        now["cost"] = cost_(n)
        extra = [r.choice([0, r.randrange(0, 50000)]) for _ in range(4)]
        day = lambda k: add_months(start, k * months, start.day)

        def growth(rate, k):
            if by == "Nominal":
                return 1 + rate / year
            if by == "Effective":
                return 1 + rate if year == 1 else F(str(mp.root(mp.mpf(1) + mp.mpf(rate.numerator) / rate.denominator, year)))
            days = (day(k + 1) - day(k)).days
            return F(str((mp.mpf(1) + mp.mpf(rate.numerator) / rate.denominator) ** (mp.mpf(days) / 365)))

        def worth(some, rate, at):
            """What payments from the period `at` on are worth at its beginning."""
            total, factor = F(0), F(1)
            for k, pay in enumerate(some):
                g = growth(rate, at + k)
                total += pay * factor if advance else pay * factor / g
                factor /= g
            return total

        cent = lambda x: rounded(x, way)
        first = now["pays"][0] if advance else 0
        real = [0] + now["pays"][1:] if advance else now["pays"]
        now["pays"] = real
        l0 = worth(real, now["rate"], 0)
        shown = [cent(l0), cent(l0) + first + extra[0] + extra[1] + extra[2] - extra[3]]
        if shown[1] < 0:
            continue
        book = [l0, l0 + shown[1] - cent(l0)] if exact else [F(x) for x in shown]
        head = [first, *shown]
        begin = f"{float(now['rate'])} {now['cost'].replace(':', '=')}"
        changes, altered, rows, k = [], [], [], 0
        when = r.randrange(1, n) if r.random() < 0.5 else None

        def spread():
            n = len(now["pays"])
            if now["cost"] == "Even":
                return (book[1] + sum(now["pays"]) - book[0]) / n, now["since"] + n
            n = int(now["cost"][9:])
            return book[1] / n, now["since"] + n

        level, until = spread()
        while True:
            if when == k:
                when = None
                paid = r.choice([0, 1000, -500])
                if r.random() < 0.3:
                    changes.append(f"{k + 1}:end:{paid}")
                    altered.append((*shown, shown[0], shown[1], 0, 0, shown[0] - shown[1] - paid))
                    break
                m = r.choice([1, 5, 12])
                new, rate = pays(m), rate_()
                kept, share = F(1), F(1)
                cut = r.random() < 0.5
                if cut:
                    kept, share = F(r.randrange(0, 101), 100), F(r.randrange(0, 101), 100)
                old = [book[0] * kept, book[1] * share]
                old_shown = [cent(x) for x in old] if cut else shown
                l = worth(new, rate, k)
                up = cent(l) - old_shown[0]
                to = max(up, -old_shown[1])
                changes.append(
                    f"{k + 1}:{'%s/%s' % (float(share), float(kept)) if cut else '-'}:{','.join(map(str, new))}:{float(rate)}:%s:{paid}"
                )
                altered.append(
                    (*shown, shown[0] - old_shown[0], shown[1] - old_shown[1], up, to,
                     shown[0] - old_shown[0] - shown[1] + old_shown[1] + to - up - paid)
                )
                shown = [cent(l), old_shown[1] + to]
                book = [l, max(F(0), old[1] + l - old[0])] if exact else [F(x) for x in shown]
                now = dict(pays=new, rate=rate, since=k)
                now["cost"] = cost_(m)
                changes[-1] = changes[-1] % now["cost"].replace(":", "=")
                level, until = spread()
            at = k - now["since"]
            if at >= len(now["pays"]) and k >= until:
                break
            pay = now["pays"][at] if at < len(now["pays"]) else 0
            g = growth(now["rate"], k)
            interest = (book[0] - pay * advance) * (g - 1)
            after = worth(now["pays"][at + 1 :], now["rate"], k + 1)  # exact: from the end, not from before
            if at + 1 >= len(now["pays"]):
                closing = 0
            elif exact:
                closing = cent(after)
            else:
                closing = shown[0] + cent(interest) - pay
            booked = closing + pay - shown[0]
            down = level - (interest if exact else booked) if now["cost"] == "Even" else level
            use = book[1] - down
            left = 0 if k + 1 >= until else cent(use) if exact else shown[1] - cent(down)
            rows.append((pay, booked, closing, shown[1] - left, left))
            shown = [closing, left]
            book = [after, use] if exact else [F(closing), F(left)]
            if exact and left == 0:
                book[1] = F(0)
            k += 1
        out.append(
            f"{start} {months} {','.join(map(str, [first] + real[1:] if advance else real))} {int(advance)} "
            f"{begin} {by} {year} {','.join(map(str, extra))} "
            f"{'|'.join(changes) or '-'} {int(exact)} {way} {','.join(map(str, head))} "
            f"{';'.join(':'.join(map(str, a)) for a in altered) or '-'} {';'.join(':'.join(map(str, a)) for a in rows)}"
        )
    write("leases.txt", out)


if __name__ == "__main__":
    numbers()
    days()
    converts()
    annuities()
    irrs()
    xirrs()
    loans()
    lates()
    stocks()
    assets()
    flats()
    small()
    leases()
