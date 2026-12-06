// Package goinvest runs github.com/goinvest/fin/cf v0.9.0 on the cases.
package goinvest

import (
	"github.com/goinvest/fin/cf"

	"github.com/ZhijieGears/finmath/bench/kit"
)

func InternalRate(in any) any {
	c := kit.Case(in)
	amounts, dates, ok := kit.Flows(c)
	if !ok || dates != nil {
		return kit.Unsupported
	}
	return kit.RateOut(c, cf.IRR(amounts), nil)
}
