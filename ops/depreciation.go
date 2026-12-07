package ops

import (
	"context"
	"slices"
	"strconv"

	"github.com/ZhijieGears/finmath/gen"
)

type month struct {
	y, m   int
	amount Dec
}

type asset struct {
	cost, salvage Dec
	start         Day
	method        gen.DepreciationMethod
	rules         string
}

func assetOf(costS gen.Decimal, start Day, m gen.DepreciationMethod) (asset, *Fault) {
	a := asset{start: start, method: m, salvage: zero}
	var p gen.ValueProblem
	if a.cost, p = ParseDec(string(costS)); p != "" {
		return a, &Fault{Problem: p, Field: "cost"}
	}
	if !m.Salvage.Set {
		return a, missing("salvage")
	}
	if a.salvage, p = ParseDec(string(m.Salvage.Value)); p != "" {
		return a, &Fault{Problem: p, Field: "salvage"}
	}
	if a.cost.Sign() <= 0 {
		return a, &Fault{Problem: ProblemNonpositive, Field: "cost"}
	}
	if a.salvage.Sign() < 0 || a.cost.Less(a.salvage) {
		return a, &Fault{Problem: ProblemNonpositive, Field: "salvage"}
	}
	if ruleSet(string(m.Kind)) != nil {
		var f *Fault
		if a.rules, f = rulesOn(string(m.Kind), start); f != nil {
			return a, f
		}
	}
	return a, nil
}

func (a asset) yearAmounts() ([]Dec, *Fault) {
	m := a.method
	if m.LifeMonths%12 != 0 {
		return nil, fault(ProblemNotWholeYears)
	}
	n := m.LifeMonths / 12
	base := a.cost.Sub(a.salvage)
	out := make([]Dec, n)
	book := a.cost
	switch m.Kind { //nolint:exhaustive // the other methods are not year-based; months handles them
	case gen.DepreciationMethodKindSumOfYearsDigits:
		if !m.Ascending.Set {
			return nil, missing("ascending")
		}
		sum := Int(int64(n * (n + 1) / 2))
		for y := 1; y <= n; y++ {
			d := n - y + 1
			if m.Ascending.Value {
				d = y
			}
			out[y-1] = work.quo(work.mul(base, Int(int64(d))), sum)
		}
		return out, nil
	case gen.DepreciationMethodKindDoubleDecliningCn:
		rate := work.quo(Int(2), Int(int64(n)))
		if n == 1 {
			out[0] = base
			return out, nil
		}
		for y := 0; y < n-2; y++ {
			out[y] = work.mul(book, rate)
			book = book.Sub(out[y])
		}
		// 企业会计准则第4号—固定资产 应用指南: the last two years share book value less salvage equally.
		half := work.quo(book.Sub(a.salvage), Int(2))
		out[n-2], out[n-1] = half, book.Sub(a.salvage).Sub(half)
		return out, nil
	}
	var rate Dec
	if m.Kind == gen.DepreciationMethodKindDecliningBalanceEs {
		// Ley 27/2014 article 12.1.b: the straight-line rate times 1.5, 2 or 2.5 by the life, at least 11%.
		coef, _ := ParseDec("2.5")
		switch {
		case n < 5:
			coef, _ = ParseDec("1.5")
		case n < 8:
			coef = Int(2)
		}
		rate = work.quo(coef, Int(int64(n)))
		if floor, _ := ParseDec("0.11"); rate.Less(floor) {
			rate = floor
		}
	} else {
		if !m.Factor.Set {
			return nil, missing("factor")
		}
		if !m.SwitchToStraightLine.Set {
			return nil, missing("switch_to_straight_line")
		}
		f, p := ParseDec(string(m.Factor.Value))
		if p != "" {
			return nil, &Fault{Problem: p, Field: "factor"}
		}
		if f.Sign() <= 0 {
			return nil, &Fault{Problem: ProblemNonpositive, Field: "factor"}
		}
		rate = work.quo(f, Int(int64(n)))
	}
	switched := false
	for y := 1; y <= n; y++ {
		left := book.Sub(a.salvage)
		var d Dec
		if y == n {
			d = left
		} else {
			d = work.mul(book, rate)
			if m.SwitchToStraightLine.Value {
				if sl := work.quo(left, Int(int64(n-y+1))); switched || d.Less(sl) {
					d, switched = sl, true
				}
			}
			if left.Less(d) {
				d = left
			}
		}
		out[y-1] = d
		book = book.Sub(d)
	}
	return out, nil
}

func (a asset) months(sc int, mode gen.RoundingMode, lim Limits) ([]month, *Fault) {
	m := a.method
	if m.LifeMonths <= 0 {
		return nil, &Fault{Problem: ProblemNonpositive, Field: "life_months"}
	}
	y, mo, d := a.start.ymd()
	if !m.StartRule.Set {
		return nil, missing("start_rule")
	}
	rule := m.StartRule.Value
	fNum, fDen := int64(1), int64(1)
	switch rule { //nolint:exhaustive // this_month starts in the acquisition month unchanged
	case gen.DepreciationMethodStartRuleNextMonth:
		mo++
		if mo > 12 {
			y, mo = y+1, 1
		}
	case gen.DepreciationMethodStartRuleDayProRata:
		md := monthDays(y, mo)
		fNum, fDen = int64(md-d+1), int64(md)
	}
	base := a.cost.Sub(a.salvage)
	var amounts []Dec
	switch m.Kind { //nolint:exhaustive // the year-based methods are yearAmounts', in the fall-through
	case gen.DepreciationMethodKindUnitsOfProduction:
		if !m.TotalUnits.Set {
			return nil, missing("total_units")
		}
		total, p := ParseDec(string(m.TotalUnits.Value))
		if p != "" {
			return nil, &Fault{Problem: p, Field: "total_units"}
		}
		if total.Sign() <= 0 {
			return nil, &Fault{Problem: ProblemNonpositive, Field: "total_units"}
		}
		if len(m.Units) == 0 {
			return nil, missing("units")
		}
		used := zero
		for _, u := range m.Units {
			ud, p := ParseDec(string(u))
			if p != "" {
				return nil, &Fault{Problem: p, Field: "units"}
			}
			if ud.Sign() < 0 {
				return nil, &Fault{Problem: ProblemNonpositive, Field: "units"}
			}
			if used = used.Add(ud); total.Less(used) {
				return nil, &Fault{Problem: ProblemOutOfRange, Field: "units"}
			}
			amounts = append(amounts, work.quo(work.mul(base, ud), total))
		}
		return a.rounded(amounts, y, mo, sc, mode, used.Cmp(total) == 0), nil
	case gen.DepreciationMethodKindStraightLine:
		amounts = spread(func(u0, u1 Fraction) Dec {
			return work.quo(work.mul(base, Int(u1.num*u0.den-u0.num*u1.den)), Int(u0.den*u1.den*int64(m.LifeMonths)))
		}, int64(m.LifeMonths), fNum, fDen)
	default:
		years, f := a.yearAmounts()
		if f != nil {
			return nil, f
		}
		amounts = spread(func(u0, u1 Fraction) Dec {
			sum := zero
			for yi, amt := range years {
				lo, hi := Fraction{int64(12 * yi), 1}, Fraction{int64(12 * (yi + 1)), 1}
				// equivalent mutant: CONDITIONALS_BOUNDARY: an overlap of 0 adds 0.
				if ov := overlap(u0, u1, lo, hi); ov.num > 0 {
					sum = work.add(sum, work.quo(work.mul(amt, Int(ov.num)), Int(ov.den*12)))
				}
			}
			return sum
		}, int64(m.LifeMonths), fNum, fDen)
	}
	if len(amounts) > lim.Periods {
		return nil, fault(ProblemOverLimit)
	}
	return a.rounded(amounts, y, mo, sc, mode, true), nil
}

func spread(amount func(u0, u1 Fraction) Dec, life, fNum, fDen int64) []Dec {
	var out []Dec
	u0 := Fraction{0, 1}
	for j := int64(0); ; j++ {
		u1 := Fraction{fNum + j*fDen, fDen}
		if u1.num >= life*u1.den {
			return append(out, amount(u0, Fraction{life, 1}))
		}
		out = append(out, amount(u0, u1))
		u0 = u1
	}
}

func overlap(a0, a1, b0, b1 Fraction) Fraction {
	lo, hi := maxF(a0, b0), minF(a1, b1)
	if !lessF(lo, hi) {
		return Fraction{0, 1}
	}
	return reduce(Fraction{hi.num*lo.den - lo.num*hi.den, hi.den * lo.den})
}

// equivalent mutant: CONDITIONALS_BOUNDARY, ARITHMETIC_BASE: maxF and minF compare with a year boundary, whose
// den is 1, and pick equal values alike; in overlap a wrong answer gives an overlap of 0 or below, which months
// skips, except between a month's two ends, which increase.
func lessF(a, b Fraction) bool { return a.num*b.den < b.num*a.den }

func maxF(a, b Fraction) Fraction {
	if lessF(a, b) {
		return b
	}
	return a
}

func minF(a, b Fraction) Fraction {
	if lessF(a, b) {
		return a
	}
	return b
}

func (a asset) rounded(amounts []Dec, y, mo, sc int, mode gen.RoundingMode, plug bool) []month {
	out := make([]month, len(amounts))
	acc, exact := zero, zero
	for i, amt := range amounts {
		exact = work.add(exact, amt)
		r := exact.Places(sc, mode).Sub(acc)
		if plug && i == len(amounts)-1 {
			r = a.cost.Sub(a.salvage).Sub(acc)
		}
		acc = acc.Add(r)
		out[i] = month{y, mo, r}
		if mo++; mo > 12 {
			y, mo = y+1, 1
		}
	}
	return out
}

func fiscalYear(y, m, end int) int {
	if m > end {
		return y + 1
	}
	return y
}

type periodAmount struct {
	label  string
	amount Dec
}

func group(ms []month, byYear bool, end int) []periodAmount {
	var out []periodAmount
	for _, m := range ms {
		label := strconv.Itoa(m.y) + "-" + twoDigits(m.m)
		if byYear {
			label = strconv.Itoa(fiscalYear(m.y, m.m, end))
		}
		if n := len(out); n > 0 && out[n-1].label == label {
			out[n-1].amount = out[n-1].amount.Add(m.amount)
			continue
		}
		out = append(out, periodAmount{label, m.amount})
	}
	return out
}

func twoDigits(n int) string {
	if n < 10 {
		return "0" + strconv.Itoa(n)
	}
	return strconv.Itoa(n)
}

func Depreciate(_ context.Context, req *gen.DepreciationRequest, lim Limits) []gen.DepreciationResult {
	out := make([]gen.DepreciationResult, len(req.Values))
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	end := req.FiscalYearEndMonth.Value
	byYear := req.Group.Value == gen.DepreciationRequestGroupYear
	for i, v := range req.Values {
		a, f := assetOf(v.Cost, DayOf(v.Start), v.Method)
		var ms []month
		if f == nil {
			ms, f = a.months(sc, mode, lim)
		}
		if f == nil && byYear && !req.FiscalYearEndMonth.Set {
			f = missing("fiscal_year_end_month")
		}
		if f != nil {
			out[i] = gen.DepreciationResult{Problem: f.problem(), Field: f.field()}
			continue
		}
		acc := zero
		res := gen.DepreciationResult{Rows: []gen.DepreciationResultRowsItem{}}
		for _, p := range group(ms, byYear, end) {
			acc = acc.Add(p.amount)
			res.Rows = append(res.Rows, gen.DepreciationResultRowsItem{
				Period: p.label, Depreciation: p.amount.Places(sc, mode).String(),
				Accumulated: acc.Places(sc, mode).String(), BookValue: a.cost.Sub(acc).Places(sc, mode).String(),
			})
		}
		res.Total = gen.NewOptString(acc.Places(sc, mode).String())
		if a.rules != "" {
			res.Rules = gen.Rules{a.rules}
		}
		out[i] = res
	}
	return out
}

func CompareDepreciation(_ context.Context, req *gen.DepreciationDifferenceRequest, lim Limits) []gen.DepreciationDifferenceResult {
	out := make([]gen.DepreciationDifferenceResult, len(req.Values))
	sc, mode := req.Rounding.Scale, req.Rounding.Mode
	end := req.FiscalYearEndMonth.Value
	for i, v := range req.Values {
		r, f := compare(v, sc, mode, end, lim)
		if !req.FiscalYearEndMonth.Set {
			r, f = gen.DepreciationDifferenceResult{}, missing("fiscal_year_end_month")
		}
		if f != nil {
			r = gen.DepreciationDifferenceResult{Problem: f.problem(), Field: f.field()}
		}
		out[i] = r
	}
	return out
}

func compare(v gen.DepreciationDifferenceRequestValuesItem, sc int, mode gen.RoundingMode, end int, lim Limits) (gen.DepreciationDifferenceResult, *Fault) {
	var res gen.DepreciationDifferenceResult
	yearly := make([][]periodAmount, 2)
	for j, m := range []gen.DepreciationMethod{v.Book, v.Tax} {
		a, f := assetOf(v.Cost, DayOf(v.Start), m)
		if f != nil {
			return res, prefixed(f, []string{"book.", "tax."}[j])
		}
		if a.rules != "" && (len(res.Rules) == 0 || res.Rules[0] != a.rules) {
			res.Rules = append(res.Rules, a.rules)
		}
		ms, f := a.months(sc, mode, lim)
		if f != nil {
			return res, prefixed(f, []string{"book.", "tax."}[j])
		}
		yearly[j] = group(ms, true, end)
	}
	var rate Dec
	if v.TaxRate.Set {
		var p gen.ValueProblem
		if rate, p = ParseDec(string(v.TaxRate.Value)); p != "" {
			return res, &Fault{Problem: p, Field: "tax_rate"}
		}
	}
	byLabel := map[string][2]Dec{}
	var labels []string
	for j, ys := range yearly {
		for _, p := range ys {
			e, ok := byLabel[p.label]
			if !ok {
				e = [2]Dec{zero, zero}
				labels = append(labels, p.label)
			}
			e[j] = p.amount
			byLabel[p.label] = e
		}
	}
	slices.Sort(labels)
	temp := zero
	res.Rows = []gen.DepreciationDifferenceResultRowsItem{}
	for _, l := range labels {
		e := byLabel[l]
		diff := e[1].Sub(e[0])
		temp = temp.Add(diff)
		row := gen.DepreciationDifferenceResultRowsItem{
			Period: l, Book: e[0].Places(sc, mode).String(), Tax: e[1].Places(sc, mode).String(),
			Difference: diff.Places(sc, mode).String(), TemporaryDifference: temp.Places(sc, mode).String(),
		}
		if v.TaxRate.Set {
			row.DeferredTax = gen.NewOptString(work.mul(temp, rate).Places(sc, mode).String())
		}
		res.Rows = append(res.Rows, row)
	}
	return res, nil
}

func prefixed(f *Fault, p string) *Fault {
	if f.Field == "" {
		return f
	}
	return &Fault{Problem: f.Problem, Field: p + f.Field}
}
