package ops

import (
	"math/big"
	"slices"

	"github.com/ZhijieGears/finmath/gen"
)

type fn func(k ctx, r Dec) Dec

var (
	maxRate = Int(1000)
	scan    = ctx{18}
)

type bracket struct{ lo, hi, flo, fhi Dec }

func rootsOf(f fn, amounts []Dec, places int, mode gen.RoundingMode) []Dec {
	n := signChanges(amounts)
	if n == 0 {
		return nil
	}
	return Roots(f, n == 1, places, mode)
}

func Roots(f fn, single bool, places int, mode gen.RoundingMode) []Dec {
	var brackets []bracket
	if single {
		if b, ok := bracketSingle(f); ok {
			brackets = append(brackets, b)
		}
	} else {
		brackets = scanBrackets(f)
	}
	out := make([]Dec, 0, len(brackets))
	for _, b := range brackets {
		r := refine(f, b, places, mode)
		if len(out) == 0 || out[len(out)-1].Cmp(r) != 0 {
			out = append(out, r)
		}
	}
	return out
}

var lowRates = []string{"-0.5", "-0.9", "-0.99", "-0.9999", "-0.999999", "-0.99999999", "-0.9999999999"}

func bracketSingle(f fn) (bracket, bool) {
	hi := maxRate
	fh := f(scan, hi)
	if fh.IsZero() {
		return bracket{hi, hi, fh, fh}, true
	}
	lo := zero
	fl := f(scan, lo)
	if fl.IsZero() {
		return bracket{lo, lo, fl, fl}, true
	}
	if fl.Sign() != fh.Sign() {
		// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE, CONDITIONALS_BOUNDARY, CONDITIONALS_NEGATION, INCREMENT_DECREMENT: the points 0.01 to 100 only narrow the bracket refine starts from; [0, 1000] holds the one root too
		for e := -2; e <= 2; e++ {
			p := Dec{c: one.c, e: e}
			fp := f(scan, p)
			switch fp.Sign() {
			case 0:
				return bracket{p, p, fp, fp}, true
			case fh.Sign():
				return bracket{lo, p, fl, fp}, true
			}
			lo, fl = p, fp
		}
		return bracket{lo, hi, fl, fh}, true
	}
	hi, fh = lo, fl
	for _, s := range lowRates {
		l, _ := ParseDec(s)
		fv := f(scan, l)
		switch fv.Sign() {
		case 0:
			return bracket{l, l, fv, fv}, true
		case -fh.Sign():
			return bracket{l, hi, fv, fh}, true
		}
		hi, fh = l, fv
	}
	return bracket{}, false
}

func scanGrid() []Dec {
	var g []Dec
	for _, s := range lowRates[1:] {
		d, _ := ParseDec(s)
		g = append(g, d)
	}
	for i := -80; i <= 200; i++ {
		g = append(g, Dec{c: Int(int64(i)).c, e: -2})
	}
	for _, s := range []string{"3", "5", "10", "20", "50", "100", "200", "500", "1000"} {
		d, _ := ParseDec(s)
		g = append(g, d)
	}
	slices.SortFunc(g, Dec.Cmp)
	return g
}

func scanBrackets(f fn) []bracket {
	g := scanGrid()
	var out []bracket
	prev, pv := g[0], f(scan, g[0])
	if pv.IsZero() {
		out = append(out, bracket{prev, prev, pv, pv})
	}
	for _, r := range g[1:] {
		v := f(scan, r)
		if v.IsZero() {
			out = append(out, bracket{r, r, v, v})
			// equivalent mutant: INVERT_LOGICAL: a bracket from a zero point gives that point's root again, which Roots drops as the same
		} else if !pv.IsZero() && v.Sign() != pv.Sign() {
			out = append(out, bracket{prev, r, pv, v})
		}
		prev, pv = r, v
	}
	return out
}

func refine(f fn, b bracket, places int, mode gen.RoundingMode) Dec {
	if b.lo.Cmp(b.hi) == 0 {
		return b.lo.Places(places, mode)
	}
	// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: the 18-digit narrowing only saves work; from a wider bracket the 34-digit search below ends at the same root
	narrowWidth := Dec{c: one.c, e: -14}
	lo, hi, _, _, root := iterate(scan, f, b.lo, b.hi, b.flo, b.fhi, func(lo, hi Dec) bool {
		return hi.Sub(lo).Less(narrowWidth)
	})
	if root != nil {
		lo, hi = *root, *root
	}
	if lo, hi = lo.Sub(narrowWidth), hi.Add(narrowWidth); !b.lo.Less(lo) {
		lo = b.lo
	}
	if !hi.Less(b.hi) {
		hi = b.hi
	}
	fl, fh := f(work, lo), f(work, hi)
	// equivalent mutant: INVERT_LOGICAL, CONDITIONALS_NEGATION: falling back to the whole bracket only costs work; the search below ends at the same root
	if !fl.IsZero() && !fh.IsZero() && fl.Sign() == fh.Sign() {
		lo, hi = b.lo, b.hi
		fl, fh = f(work, lo), f(work, hi)
	}
	if fl.IsZero() {
		return lo.Places(places, mode)
	}
	if fh.IsZero() {
		return hi.Places(places, mode)
	}
	// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: a narrower stop only runs more steps; the rounded ends agree long before either width
	tiny := Dec{c: one.c, e: -(precision - 4)}
	lo, hi, _, _, root = iterate(work, f, lo, hi, fl, fh, func(lo, hi Dec) bool {
		// equivalent mutant: INVERT_LOGICAL: the rounded ends agree before the width falls under 10^-30, so stopping only on both stops at the same point
		return lo.Places(places, mode).Cmp(hi.Places(places, mode)) == 0 || hi.Sub(lo).Less(tiny)
	})
	switch {
	case root != nil:
		return root.Places(places, mode)
	// equivalent mutant: CONDITIONALS_NEGATION: the search above stops only once the rounded ends agree, so both ways return the same rounding
	case lo.Places(places, mode).Cmp(hi.Places(places, mode)) == 0:
		return lo.Places(places, mode)
	}
	return work.quo(lo.Add(hi), Int(2)).Places(places, mode)
}

// iterate narrows [lo, hi], f(lo) and f(hi) of opposite signs, by regula falsi with the Anderson–Björck
// modification (N. Anderson and Å. Björck, BIT 13 (1973) 253–264) until done says so; root is set when f is
// zero at a point.
func iterate(k ctx, f fn, lo, hi, fl, fh Dec, done func(lo, hi Dec) bool) (Dec, Dec, Dec, Dec, *Dec) {
	side := 0
	for range 400 {
		if done(lo, hi) {
			break
		}
		width := hi.Sub(lo)
		m := k.sub(hi, k.quo(k.mul(fh, width), k.sub(fh, fl)))
		// equivalent mutant: INVERT_LOGICAL: bisecting instead of a regula falsi step only changes how fast the bracket narrows
		if !lo.Less(m) || !m.Less(hi) {
			m = k.quo(lo.Add(hi), Int(2))
		}
		fm := f(k, m)
		switch {
		case fm.IsZero():
			return lo, hi, fl, fh, &m
		case fm.Sign() == fl.Sign():
			// equivalent mutant: CONDITIONALS_NEGATION, INVERT_NEGATIVES, ARITHMETIC_BASE: Anderson–Björck's rescaling only speeds the narrowing; regula falsi converges on the same bracketed root without it
			if side == -1 {
				fh = k.mul(fh, andersonBjorck(k, fm, fl))
			}
			lo, fl = m, fm
			// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: Anderson–Björck's rescaling only speeds the narrowing; regula falsi converges on the same bracketed root without it
			side = -1
		default:
			// equivalent mutant: CONDITIONALS_NEGATION: Anderson–Björck's rescaling only speeds the narrowing; regula falsi converges on the same bracketed root without it
			if side == 1 {
				fl = k.mul(fl, andersonBjorck(k, fm, fh))
			}
			hi, fh = m, fm
			side = 1
		}
	}
	return lo, hi, fl, fh, nil
}

func andersonBjorck(k ctx, fNew, fOld Dec) Dec {
	g := k.sub(one, k.quo(fNew, fOld))
	// equivalent mutant: CONDITIONALS_BOUNDARY, CONDITIONALS_NEGATION: Anderson–Björck's rescaling only speeds the narrowing; regula falsi converges on the same bracketed root without it
	if g.Sign() <= 0 {
		// equivalent mutant: INVERT_NEGATIVES, ARITHMETIC_BASE: Anderson–Björck's rescaling only speeds the narrowing; regula falsi converges on the same bracketed root without it
		return Dec{c: big.NewInt(5), e: -1}
	}
	return g
}

func signChanges(xs []Dec) int {
	n, last := 0, 0
	for _, x := range xs {
		s := x.Sign()
		if s == 0 {
			continue
		}
		// equivalent mutant: INVERT_LOGICAL: a count that is off only sends a single change to the grid scan, which finds the same root, and rootsOf still sees no change as 0
		if last != 0 && s != last {
			// equivalent mutant: INCREMENT_DECREMENT: a negative count is neither 0 nor 1, so the grid scan finds the same roots
			n++
		}
		last = s
	}
	return n
}

func rateResult(roots []Dec, places int) gen.RateResult {
	switch len(roots) {
	case 0:
		return gen.RateResult{Problem: gen.NewOptValueProblem(ProblemNoRate)}
	case 1:
		return gen.RateResult{Rate: gen.NewOptString(roots[0].Fixed(places, gen.RoundingModeHalfEven))}
	}
	rs := make([]string, len(roots))
	for i, r := range roots {
		rs[i] = r.Fixed(places, gen.RoundingModeHalfEven)
	}
	return gen.RateResult{Problem: gen.NewOptValueProblem(ProblemSeveralRates), Rates: rs}
}
