package main

import (
	"github.com/ZhijieGears/finmath/bench/cand/own"
	"github.com/ZhijieGears/finmath/bench/kit"
)

func main() {
	own.Cache = false
	kit.Footprint(map[string]func(map[string]any) any{
		"build-schedules.json": own.Schedules, "solve-time-values.json": own.TimeValues, "accrue-interest.json": own.Accruals,
		"year-fractions.json": own.YearFractions, "internal-rates.json": own.InternalRates,
		"annual-percentage-rates.json": own.APR, "convert-rates.json": own.Convert, "depreciate.json": own.Depreciate,
		"compare-depreciation.json": own.CompareDepreciation, "cost-inventory.json": own.Inventory,
		"amortise-effective-interest.json": own.EffectiveInterest, "measure-leases.json": own.Leases,
	})
}
