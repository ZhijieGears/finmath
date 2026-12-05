package main

import (
	"github.com/ZhijieGears/finmath/bench/kit"

	_ "github.com/ZhijieGears/finmath/gen"
)

func main() {
	kit.Footprint(map[string]func(map[string]any) any{
		"build-schedules.json": nothing, "solve-time-values.json": nothing, "accrue-interest.json": nothing,
		"year-fractions.json": nothing, "internal-rates.json": nothing, "annual-percentage-rates.json": nothing,
		"convert-rates.json": nothing, "depreciate.json": nothing, "compare-depreciation.json": nothing,
		"cost-inventory.json": nothing, "amortise-effective-interest.json": nothing, "measure-leases.json": nothing,
	})
}

func nothing(map[string]any) any { return nil }
