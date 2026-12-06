package main

import (
	"math"
	"math/big"
	"slices"
)

type bracket struct{ a, b D }

// rootGrid is where roots looks for sign changes in (−1, 1000]: just above −1, every 0.001 from −0.99 to 3, then
// coarser to 1000.
var rootGrid = func() []D {
	var g []D
	for _, k := range []int32{10, 8, 6, 4, 3, 2} {
		g = append(g, add(num(-1), apdN(1, -k)))
	}
	for i := int64(-990); i <= 3000; i++ {
		g = append(g, apdN(i, -3))
	}
	for _, x := range []int64{4, 5, 7, 10, 20, 50, 100, 200, 500, 1000} {
		g = append(g, num(x))
	}
	return g
}()

// estimate is f in float64 with the size of the terms it adds up: where |value| is above 1e-9 of the size, its sign
// is f's (float64 keeps about 16 digits); closer to zero the sign comes from f in decimals.
type estimate func(r float64) (value, size float64)

func sign(f func(D) D, est estimate, r D) int {
	x, _ := r.Float64()
	if v, size := est(x); math.Abs(v) > 1e-9*size {
		if v > 0 {
			return 1
		}
		return -1
	}
	return f(r).Sign()
}

// roots returns every root of f found from the sign changes on rootGrid, each narrowed by bisection until both ends
// of its bracket round alike at places by mode.
func roots(f func(D) D, est estimate, places int, mode string) []D {
	var brackets []bracket
	var prevX D
	prev := 0
	for _, r := range rootGrid {
		s := sign(f, est, r)
		switch {
		case s == 0:
			brackets = append(brackets, bracket{r, r})
		case prev != 0 && s != prev:
			brackets = append(brackets, bracket{prevX, r})
		}
		prevX, prev = r, s
	}
	var out []D
	two := num(2)
	for _, br := range brackets {
		a, b := br.a, br.b
		if cmp(a, b) != 0 {
			fa := f(a)
			for range 400 {
				if cmp(rnd(a, places, mode), rnd(b, places, mode)) == 0 {
					break
				}
				m := div(add(a, b), two)
				fm := f(m)
				if fm.IsZero() {
					a, b = m, m
					break
				}
				if (fm.Sign() > 0) == (fa.Sign() > 0) {
					a, fa = m, fm
				} else {
					b = m
				}
			}
		}
		x := rnd(a, places, mode)
		if len(out) == 0 || cmp(out[len(out)-1], x) != 0 {
			out = append(out, x)
		}
	}
	return out
}

// npvDated is r ↦ Σ a × (1 + r)^−t (0 where 1 + r ≤ 0), with an estimate. The times are exact fractions with a
// common denominator q, so each term is w^(t × q) for w = (1 + r)^(−1/q), raised from the term before it.
func npvDated(amounts []D, times []*big.Rat) (func(D) D, estimate) {
	q := big.NewInt(1)
	for _, t := range times {
		g := new(big.Int).GCD(nil, nil, q, t.Denom())
		q.Mul(q, new(big.Int).Quo(t.Denom(), g))
	}
	order := make([]int, len(times))
	steps := make([]*big.Int, len(times))
	for i := range order {
		order[i] = i
	}
	slices.SortStableFunc(order, func(i, j int) int { return times[i].Cmp(times[j]) })
	last := new(big.Int)
	for _, i := range order {
		n := new(big.Int).Mul(times[i].Num(), new(big.Int).Quo(q, times[i].Denom()))
		steps[i] = new(big.Int).Sub(n, last)
		last = n
	}
	qd := dec(q.String())
	floats := make([]float64, len(times))
	af := make([]float64, len(times))
	for i, t := range times {
		floats[i], _ = t.Float64()
		af[i], _ = amounts[i].Float64()
	}
	f := func(r D) D {
		g := add(one, r)
		if g.Sign() <= 0 {
			return zero
		}
		w := wideDiv(one, g)
		if q.Cmp(big.NewInt(1)) != 0 {
			w = widePow(g, wideDiv(num(-1), qd))
		}
		s, p := zero, one
		for _, i := range order {
			p = wideMul(p, wideIntPow(w, steps[i]))
			s = wideAdd(s, wideMul(amounts[i], p))
		}
		return round34(s)
	}
	est := func(r float64) (float64, float64) {
		if 1+r <= 0 {
			return 0, 1
		}
		v, size := 0.0, 0.0
		for i, t := range floats {
			x := af[i] * math.Pow(1+r, -t)
			v += x
			size += math.Abs(x)
		}
		return v, size
	}
	return f, est
}

func signChanges(xs []D) int {
	n, last := 0, 0
	for _, x := range xs {
		s := x.Sign()
		if s != 0 && last != 0 && s != last {
			n++
		}
		if s != 0 {
			last = s
		}
	}
	return n
}

func sortedUnique(xs []date) []date {
	slices.SortFunc(xs, func(a, b date) int { return a.Compare(b) })
	return slices.CompactFunc(xs, func(a, b date) bool { return a.Equal(b) })
}
