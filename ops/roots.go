package ops

import (
	"github.com/ZhijieGears/finmath/gen"
)

type fn func(k ctx, r Dec) Dec

var (
	minusOne = Int(-1)
	maxRate  = Int(1000)
	scan     = ctx{18}
)

func Roots(f fn, single bool, places int, mode gen.RoundingMode) []Dec {
	var brackets [][2]Dec
	if single {
		if b, ok := bracketSingle(f); ok {
			brackets = append(brackets, b)
		}
	} else {
		brackets = scanBrackets(f)
	}
	out := make([]Dec, 0, len(brackets))
	for _, b := range brackets {
		r := refine(f, b[0], b[1], places, mode)
		if len(out) == 0 || out[len(out)-1].Cmp(r) != 0 {
			out = append(out, r)
		}
	}
	return out
}

var lowRates = []string{"-0.5", "-0.9", "-0.99", "-0.9999", "-0.999999", "-0.99999999", "-0.9999999999"}

func bracketSingle(f fn) ([2]Dec, bool) {
	hi := maxRate
	fh := f(scan, hi).Sign()
	if fh == 0 {
		return [2]Dec{hi, hi}, true
	}
	lo := zero
	fl := f(scan, lo).Sign()
	if fl == 0 {
		return [2]Dec{lo, lo}, true
	}
	if fl != fh {
		return [2]Dec{lo, hi}, true
	}
	for _, s := range lowRates {
		l, _ := ParseDec(s)
		switch f(scan, l).Sign() {
		case 0:
			return [2]Dec{l, l}, true
		case -fh:
			return [2]Dec{l, lo}, true
		}
		lo = l
	}
	return [2]Dec{}, false
}

func scanGrid() []Dec {
	var g []Dec
	for _, s := range lowRates[1:] {
		d, _ := ParseDec(s)
		g = append(g, d)
	}
	for i := -80; i <= 200; i++ { // −0.80 to 2.00 by 0.01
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

func scanBrackets(f fn) [][2]Dec {
	g := scanGrid()
	var out [][2]Dec
	prev, ps := g[0], f(scan, g[0]).Sign()
	if ps == 0 {
		out = append(out, [2]Dec{prev, prev})
	}
	for _, r := range g[1:] {
		s := f(scan, r).Sign()
		switch {
		case s == 0:
			out = append(out, [2]Dec{r, r})
		case ps != 0 && s != ps:
			out = append(out, [2]Dec{prev, r})
		}
		prev, ps = r, s
	}
	return out
}

func refine(f fn, lo, hi Dec, places int, mode gen.RoundingMode) Dec {
	if lo.Cmp(hi) == 0 {
		return lo.Places(places, mode)
	}
	fl, fh := f(work, lo), f(work, hi)
	if fl.IsZero() {
		return lo.Places(places, mode)
	}
	if fh.IsZero() {
		return hi.Places(places, mode)
	}
	tiny := Dec{c: one.c, e: -(precision - 4)}
	side := 0
	for i := 0; i < 400; i++ {
		if a, b := lo.Places(places, mode), hi.Places(places, mode); a.Cmp(b) == 0 {
			return a
		}
		width := hi.Sub(lo)
		if width.Less(tiny) {
			break
		}
		var m Dec
		if i%4 == 3 {
			m = work.quo(lo.Add(hi), Int(2))
		} else {
			m = work.sub(hi, work.quo(work.mul(fh, width), work.sub(fh, fl)))
			if !lo.Less(m) || !m.Less(hi) {
				m = work.quo(lo.Add(hi), Int(2))
			}
		}
		fm := f(work, m)
		switch {
		case fm.IsZero():
			return m.Places(places, mode)
		case fm.Sign() == fl.Sign():
			lo, fl = m, fm
			if side == -1 {
				fh = work.quo(fh, Int(2))
			}
			side = -1
		default:
			hi, fh = m, fm
			if side == 1 {
				fl = work.quo(fl, Int(2))
			}
			side = 1
		}
	}
	return work.quo(lo.Add(hi), Int(2)).Places(places, mode)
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
