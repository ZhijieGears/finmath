package main

import (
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
