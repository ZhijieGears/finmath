package main

import (
	// The baseline carries finmath/gen as our own does; carrying it here too keeps the difference to the library alone
	// (devkit v0.12.5 README, bench/footprint).
	_ "github.com/ZhijieGears/finmath/gen"

	"github.com/ZhijieGears/finmath/bench/cand/alpeb"
	"github.com/ZhijieGears/finmath/bench/kit"
)

func main() {
	kit.Footprint(map[string]func(map[string]any) any{
		"solve-time-values.json": alpeb.TimeValue, "internal-rates.json": alpeb.InternalRate,
		"convert-rates.json": alpeb.Convert, "year-fractions.json": alpeb.YearFraction,
		"depreciate.json": func(c map[string]any) any { alpeb.Accelerated(c); return alpeb.StraightLine(c) },
	})
}
