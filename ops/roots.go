package ops

import (
	"math/big"

	"github.com/ZhijieGears/finmath/gen"
)

type fn func(k ctx, r Dec) Dec

var (
	minusOne = Int(-1)
	maxRate  = Int(1000)
	scan     = ctx{18}
	half     = Dec{c: big.NewInt(5), e: -1}
)

// bracket holds two rates and f at them in the scanning precision, of opposite signs; lo == hi when f(lo) is zero.
type bracket struct{ lo, hi, flo, fhi Dec }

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

// upRates step by ten from 0.01, so a bracket found on them is at most ten times wider than its low end and the
// iteration starts near the root instead of across [0, 1000].
var upRates = [...]Dec{{c: one.c, e: -2}, {c: one.c, e: -1}, {c: one.c}, {c: one.c, e: 1}, {c: one.c, e: 2}}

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
		for _, p := range upRates {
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
	sortDecs(g)
	return g
}

func sortDecs(g []Dec) {
	for i := 1; i < len(g); i++ {
		for j := i; j > 0 && g[j].Less(g[j-1]); j-- {
			g[j], g[j-1] = g[j-1], g[j]
		}
	}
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
		switch {
		case v.IsZero():
			out = append(out, bracket{r, r, v, v})
		case !pv.IsZero() && v.Sign() != pv.Sign():
			out = append(out, bracket{prev, r, pv, v})
		}
		prev, pv = r, v
	}
	return out
}

// narrowWidth is where the scanning precision hands over: 1e-14, well above its 18 digits' error.
var narrowWidth = Dec{c: one.c, e: -14}

// refine finds the root in b rounded to places: first in the scanning precision down to narrowWidth, then, once the
// working precision confirms that the narrowed ends (widened by narrowWidth) still have opposite signs, in the
// working precision until both ends round alike, so the result is the root correctly rounded. Should the working
// precision not confirm them, it starts again from b's ends.
func refine(f fn, b bracket, places int, mode gen.RoundingMode) Dec {
	if b.lo.Cmp(b.hi) == 0 {
		return b.lo.Places(places, mode)
	}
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
	tiny := Dec{c: one.c, e: -(precision - 4)}
	lo, hi, _, _, root = iterate(work, f, lo, hi, fl, fh, func(lo, hi Dec) bool {
		return lo.Places(places, mode).Cmp(hi.Places(places, mode)) == 0 || hi.Sub(lo).Less(tiny)
	})
	switch {
	case root != nil:
		return root.Places(places, mode)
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
		if !lo.Less(m) || !m.Less(hi) {
			m = k.quo(lo.Add(hi), Int(2))
		}
		fm := f(k, m)
		switch {
		case fm.IsZero():
			return lo, hi, fl, fh, &m
		case fm.Sign() == fl.Sign():
			if side == -1 {
				fh = k.mul(fh, andersonBjorck(k, fm, fl))
			}
			lo, fl = m, fm
			side = -1
		default:
			if side == 1 {
				fl = k.mul(fl, andersonBjorck(k, fm, fh))
			}
			hi, fh = m, fm
			side = 1
		}
	}
	return lo, hi, fl, fh, nil
}

// andersonBjorck is the factor for the kept end's value when the same end moved twice: 1 − f(new)/f(old), or ½
// when that is not positive.
func andersonBjorck(k ctx, fNew, fOld Dec) Dec {
	g := k.sub(one, k.quo(fNew, fOld))
	if g.Sign() <= 0 {
		return half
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
		if last != 0 && s != last {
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
