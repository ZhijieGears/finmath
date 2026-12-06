// Package goxirr runs github.com/cskr/go-xirr v1.0.2 on the cases.
package goxirr

import (
	xirr "github.com/cskr/go-xirr"

	"github.com/ZhijieGears/finmath/bench/kit"
)

func InternalRate(in any) any {
	c := kit.Case(in)
	amounts, dates, ok := kit.Flows(c)
	if !ok || dates == nil || !kit.Act365(c) {
		return kit.Unsupported
	}
	ps := make([]xirr.Payment, len(amounts))
	for i := range amounts {
		ps[i] = xirr.Payment{Date: dates[i], Amount: amounts[i]}
	}
	r, err := xirr.Compute(ps)
	return kit.RateOut(c, r, err)
}
