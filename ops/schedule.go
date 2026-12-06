package ops

import (
	"context"

	"github.com/ZhijieGears/finmath/gen"
)

type rateAt struct {
	from Day
	rate Dec
}

func ratesOf(rs []gen.RatePeriod, first Day) ([]rateAt, *Fault) {
	out := make([]rateAt, len(rs))
	for i, r := range rs {
		d, p := ParseDec(string(r.Rate))
		if p != "" {
			return nil, &Fault{Problem: p, Field: "rates"}
		}
		out[i] = rateAt{DayOf(r.From), d}
		if i > 0 && out[i].from <= out[i-1].from {
			return nil, &Fault{Problem: ProblemDatesOutOfOrder, Field: "rates"}
		}
	}
	if out[0].from > first {
		return nil, fault(ProblemRatesStartLate)
	}
	return out, nil
}

func in(rs []rateAt, d Day) int {
	i := 0
	for i+1 < len(rs) && rs[i+1].from <= d {
		i++
	}
	return i
}

type loanTerms struct {
	principal Dec
	start     Day
	method    gen.LoanMethod
	rates     []rateAt
	actual    bool
	split     bool
	freq      string
	dates     []Day
	dayCount  gen.DayCount
	hasDC     bool
	keep      bool
	anchor    Day
	from      int
	given     int
	limit     int
}

func loanOf(v gen.Loan, dc gen.OptDayCount, lim Limits) (loanTerms, *Fault) {
	t := loanTerms{start: DayOf(v.Start), method: v.Method, dayCount: dc.Value, hasDC: dc.Set, limit: lim.Periods}
	var p gen.ValueProblem
	if t.principal, p = ParseDec(string(v.Principal)); p != "" {
		return t, &Fault{Problem: p, Field: "principal"}
	}
	if t.principal.Sign() <= 0 {
		return t, &Fault{Problem: ProblemNonpositive, Field: "principal"}
	}
	switch {
	case !v.Interest.Set:
		return t, missing("interest")
	case !v.Frequency.Set:
		return t, missing("frequency")
	case len(v.Rates) > 1 && !v.RateChange.Set:
		return t, missing("rate_change")
	}
	t.freq = string(v.Frequency.Value)
	t.actual = v.Interest.Value == gen.LoanInterestActualDays
	t.split = v.RateChange.Set && v.RateChange.Value == gen.LoanRateChangeSplitDays
	if v.Method == gen.LoanMethodAnnuity && len(v.Rates) > 1 {
		if !v.InstalmentOnRateChange.Set {
			return t, missing("instalment_on_rate_change")
		}
		t.keep = v.InstalmentOnRateChange.Value == gen.LoanInstalmentOnRateChangeKeep
	}
	switch {
	case len(v.Dates) > 0:
		if len(v.Dates) > lim.Periods {
			return t, fault(ProblemOverLimit)
		}
		prev := t.start
		for _, d := range v.Dates {
			day := DayOf(d)
			if day <= prev {
				return t, &Fault{Problem: ProblemDatesOutOfOrder, Field: "dates"}
			}
			t.dates = append(t.dates, day)
			prev = day
		}
		t.anchor, t.from = prev, -len(t.dates)+1
	case !v.Periods.Set:
		return t, missing("periods")
	default:
		if v.Periods.Value > lim.Periods {
			return t, fault(ProblemOverLimit)
		}
		anchor, from := t.start, 1
		if v.FirstPayment.Set {
			anchor, from = DayOf(v.FirstPayment.Value), 0
			if anchor <= t.start {
				return t, &Fault{Problem: ProblemDatesOutOfOrder, Field: "first_payment"}
			}
		}
		for k := range v.Periods.Value {
			t.dates = append(t.dates, step(anchor, t.freq, k+from))
		}
		t.anchor, t.from = anchor, from
	}
	t.given = len(t.dates)
	rs, f := ratesOf(v.Rates, t.start)
	if f != nil {
		return t, f
	}
	t.rates = rs
	return t, nil
}

func (t loanTerms) periodInterest(balance Dec, k int, a, b Day) (Dec, *Fault) {
	ppy := Int(int64(periodsPerYear(t.freq)))
	i := in(t.rates, a)
	j := in(t.rates, b-1)
	regular := k > 0 || step(a, t.freq, 1) == b || step(b, t.freq, -1) == a
	if !t.actual && regular && (i == j || !t.split) {
		return work.quo(work.mul(balance, t.rates[i].rate), ppy), nil
	}
	if !t.hasDC {
		return zero, missing("day_count")
	}
	if !t.split {
		j = i
	}
	sum := zero
	for x := i; x <= j; x++ {
		from, to := a, b
		if x > i {
			from = t.rates[x].from
		}
		if x < j {
			to = t.rates[x+1].from
		}
		_, f, p := YearFraction(t.dayCount, from, to, Counting{Frequency: t.freq, Maturity: t.dates[len(t.dates)-1], HasMaturity: true})
		if p != nil {
			return zero, p
		}
		sum = work.add(sum, f.times(work.mul(balance, t.rates[x].rate)))
	}
	return sum, nil
}

func annuity(b, i Dec, m int) Dec {
	if i.IsZero() {
		return work.quo(b, Int(int64(m)))
	}
	return work.quo(work.mul(b, i), one.Sub(work.powInt(one.Add(i), -m)))
}

func BuildSchedules(_ context.Context, req *gen.ScheduleRequest, lim Limits) []gen.ScheduleResult {
	out := make([]gen.ScheduleResult, len(req.Values))
	for i, v := range req.Values {
		t, f := loanOf(v, req.DayCount, lim)
		if f == nil {
			out[i], f = t.schedule(req.Rounding.Scale, req.Rounding.Mode)
		}
		if f != nil {
			out[i] = gen.ScheduleResult{Problem: f.problem(), Field: f.field()}
		}
	}
	return out
}

func (t loanTerms) schedule(sc int, mode gen.RoundingMode) (gen.ScheduleResult, *Fault) {
	n := len(t.dates)
	ppy := Int(int64(periodsPerYear(t.freq)))
	balance := t.principal
	var res gen.ScheduleResult
	var instalment, fixedPrincipal Dec
	totalPay, totalInt := zero, zero
	prevRate := -1
	a := t.start
	bulletInterest := zero
	changed := false
	for k := 0; k < len(t.dates); k++ {
		b := t.dates[k]
		ri := in(t.rates, a)
		raw, f := t.periodInterest(balance, k, a, b)
		if f != nil {
			return res, f
		}
		last := k == n-1 && (!t.keep || !changed)
		if t.method == gen.LoanMethodBullet {
			bulletInterest = work.add(bulletInterest, raw)
			if !last {
				a = b
				continue
			}
		}
		interest := raw.Places(sc, mode)
		var principal Dec
		switch t.method { //nolint:exhaustive // interest_only repays nothing before the last period, the default
		case gen.LoanMethodAnnuity:
			if ri != prevRate && (prevRate < 0 || t.rates[ri].rate.Cmp(t.rates[prevRate].rate) != 0) {
				switch {
				case k == 0:
					instalment = annuity(balance, work.quo(t.rates[ri].rate, ppy), n).Places(sc, mode)
					res.Instalment = gen.NewOptString(instalment.String())
				case t.keep:
					changed = true
				default:
					instalment = annuity(balance, work.quo(t.rates[ri].rate, ppy), n-k).Places(sc, mode)
				}
			}
			principal = instalment.Sub(interest)
			if t.keep && changed {
				if principal.Sign() <= 0 {
					return res, fault(ProblemPaymentBelowInterest)
				}
				last = !principal.Less(balance)
				if !last && k == len(t.dates)-1 {
					if len(t.dates) >= t.limit {
						return res, fault(ProblemOverLimit)
					}
					t.dates = append(t.dates, step(t.anchor, t.freq, len(t.dates)+t.from))
				}
			}
			if principal.Sign() < 0 && !last {
				return res, fault(ProblemPaymentBelowInterest)
			}
		case gen.LoanMethodEqualPrincipal:
			if k == 0 {
				fixedPrincipal = work.quo(t.principal, Int(int64(n))).Places(sc, mode)
			}
			principal = fixedPrincipal
			if balance.Less(principal) {
				principal = balance
			}
		case gen.LoanMethodBullet:
			interest = bulletInterest.Places(sc, mode)
			principal = zero
		default:
			principal = zero
		}
		prevRate = ri
		if last {
			principal = balance
		}
		payment := principal.Add(interest)
		if k == 0 && t.method == gen.LoanMethodEqualPrincipal {
			res.Instalment = gen.NewOptString(payment.String())
		}
		balance = balance.Sub(principal)
		totalPay, totalInt = totalPay.Add(payment), totalInt.Add(interest)
		res.Rows = append(res.Rows, gen.ScheduleRow{
			Period: len(res.Rows) + 1, Date: b.Time(), Rate: t.rates[ri].rate.Trim(),
			Payment: payment.String(), Principal: principal.Places(sc, mode).String(), Interest: interest.String(),
			Balance: balance.Places(sc, mode).String(),
		})
		if last {
			break
		}
		a = b
	}
	res.TotalPayment = gen.NewOptString(totalPay.Places(sc, mode).String())
	res.TotalInterest = gen.NewOptString(totalInt.Places(sc, mode).String())
	return res, nil
}
