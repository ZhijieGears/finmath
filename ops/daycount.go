package ops

import (
	"context"
	"math/big"
	"time"

	"github.com/ZhijieGears/finmath/gen"
)

type Fraction struct{ num, den int64 }

func (f Fraction) Dec() Dec { return work.quo(Int(f.num), Int(f.den)) }

func (f Fraction) times(x Dec) Dec {
	return work.quo(Dec{c: new(big.Int).Mul(x.c, big.NewInt(f.num)), e: x.e}, Int(f.den))
}

type Counting struct {
	Maturity     Day
	HasMaturity  bool
	Frequency    string
	RefStart     Day
	RefEnd       Day
	HasReference bool
	Holidays     map[Day]bool
}

func YearFraction(c gen.DayCount, start, end Day, k Counting) (int, Fraction, *Fault) {
	if end < start {
		return 0, Fraction{}, fault(ProblemEndBeforeStart)
	}
	days := int64(end - start)
	switch c { //nolint:exhaustive // the 30/360 family is thirty's, after the switch
	case gen.DayCountAct360:
		return int(days), Fraction{days, 360}, nil
	case gen.DayCountAct365Fixed:
		return int(days), Fraction{days, 365}, nil
	case gen.DayCountAct365L:
		if k.Frequency == "" {
			return 0, Fraction{}, missing("frequency")
		}
		y, _, _ := end.ymd()
		den := int64(365)
		if k.Frequency == "annual" && feb29s(start, end) > 0 || k.Frequency != "annual" && leap(y) {
			den = 366
		}
		return int(days), Fraction{days, den}, nil
	case gen.DayCountActActIsda:
		return int(days), actActISDA(start, end), nil
	case gen.DayCountActActIcma:
		if !k.HasReference {
			return 0, Fraction{}, missing("reference_start")
		}
		if k.Frequency == "" {
			return 0, Fraction{}, missing("frequency")
		}
		if k.RefEnd <= k.RefStart || start < k.RefStart || end > k.RefEnd {
			return 0, Fraction{}, fault(ProblemOutsideReferencePeriod)
		}
		return int(days), Fraction{days, int64(periodsPerYear(k.Frequency)) * int64(k.RefEnd-k.RefStart)}, nil
	case gen.DayCountActActAfb:
		return int(days), actActAFB(start, end), nil
	case gen.DayCountNl365:
		n := days - int64(feb29s(start, end))
		return int(n), Fraction{n, 365}, nil
	case gen.DayCountBus252:
		n := int64(0)
		for d := start; d < end; d++ {
			if wd := d.Time().Weekday(); wd != time.Saturday && wd != time.Sunday && !k.Holidays[d] {
				n++
			}
		}
		return int(n), Fraction{n, 252}, nil
	case gen.DayCountOneOne:
		return int(days), Fraction{1, 1}, nil
	}
	n, f := thirty(c, start, end, k)
	if f != nil {
		return 0, Fraction{}, f
	}
	return n, Fraction{int64(n), 360}, nil
}

func thirty(c gen.DayCount, start, end Day, k Counting) (int, *Fault) {
	y1, m1, d1 := start.ymd()
	y2, m2, d2 := end.ymd()
	switch c { //nolint:exhaustive // only the 30/360 family reaches thirty
	case gen.DayCount30360:
		if d1 == 31 {
			d1 = 30
		}
		if d2 == 31 && d1 == 30 {
			d2 = 30
		}
	case gen.DayCount30e360:
		d1, d2 = min(d1, 30), min(d2, 30)
	case gen.DayCount30e360Isda:
		if start.lastOfMonth() {
			d1 = 30
		}
		if end.lastOfMonth() {
			if m2 == 2 && !k.HasMaturity {
				return 0, missing("maturity")
			}
			if m2 != 2 || end != k.Maturity {
				d2 = 30
			}
		}
	case gen.DayCount30360Us:
		febEnd1 := m1 == 2 && start.lastOfMonth()
		if febEnd1 && m2 == 2 && end.lastOfMonth() {
			d2 = 30
		}
		if febEnd1 {
			d1 = 30
		}
		if d2 == 31 && d1 >= 30 {
			d2 = 30
		}
		if d1 == 31 {
			d1 = 30
		}
	}
	return 360*(y2-y1) + 30*(m2-m1) + d2 - d1, nil
}

func yearLength(y int) int64 {
	if leap(y) {
		return 366
	}
	return 365
}

// actActISDA is the days in each calendar year over that year's length, summed over 365 × 366.
func actActISDA(start, end Day) Fraction {
	y1, _, _ := start.ymd()
	y2, _, _ := end.ymd()
	const den = 365 * 366
	if y1 == y2 {
		return Fraction{int64(end-start) * (den / yearLength(y1)), den}
	}
	num := int64(dayOf(y1+1, 1, 1)-start)*(den/yearLength(y1)) + int64(y2-y1-1)*den + int64(end-dayOf(y2, 1, 1))*(den/yearLength(y2))
	return Fraction{num, den}
}

// actActAFB counts whole years back from end, then the rest over 366 when a 29 February lies from start
// (included) to the rest's end (excluded), else 365. Counting back from 28 February in a leap year lands on 29
// February. Both as QuantLib 1.44 ActualActual::AFB_Impl.
func actActAFB(start, end Day) Fraction {
	years := int64(0)
	t := end
	for {
		b := t.addMonths(-12)
		y, m, d := b.ymd()
		if m == 2 && d == 28 && leap(y) {
			b++
		}
		if b < start {
			break
		}
		years++
		t = b
	}
	den := int64(365)
	if feb29s(start-1, t-1) > 0 {
		den = 366
	}
	return Fraction{years*den + int64(t-start), den}
}

func YearFractions(_ context.Context, req *gen.YearFractionRequest) []gen.YearFractionResult {
	out := make([]gen.YearFractionResult, len(req.Values))
	for i, v := range req.Values {
		k := Counting{Maturity: DayOf(v.Maturity.Value), HasMaturity: v.Maturity.Set}
		if v.Frequency.Set {
			k.Frequency = string(v.Frequency.Value)
		}
		if v.ReferenceStart.Set != v.ReferenceEnd.Set {
			field := "reference_end"
			if !v.ReferenceStart.Set {
				field = "reference_start"
			}
			out[i] = gen.YearFractionResult{Problem: gen.NewOptValueProblem(ProblemMissingField), Field: gen.NewOptString(field)}
			continue
		}
		if v.ReferenceStart.Set {
			k.HasReference, k.RefStart, k.RefEnd = true, DayOf(v.ReferenceStart.Value), DayOf(v.ReferenceEnd.Value)
		}
		// equivalent mutant: CONDITIONALS_BOUNDARY: an empty map answers every lookup as a nil map does.
		if len(v.Holidays) > 0 {
			k.Holidays = make(map[Day]bool, len(v.Holidays))
			for _, h := range v.Holidays {
				k.Holidays[DayOf(h)] = true
			}
		}
		days, f, p := YearFraction(req.Convention, DayOf(v.Start), DayOf(v.End), k)
		if p != nil {
			out[i] = gen.YearFractionResult{Problem: p.problem(), Field: p.field()}
			continue
		}
		out[i] = gen.YearFractionResult{Days: gen.NewOptInt(days), YearFraction: gen.NewOptString(f.Dec().Sig())}
	}
	return out
}
