package main

import (
	// The baseline carries finmath/gen as our own does; carrying it here too keeps the difference to the library alone
	// (devkit v0.12.5 README, bench/footprint).
	_ "github.com/ZhijieGears/finmath/gen"

	"github.com/ZhijieGears/finmath/bench/cand/gofinancial"
	"github.com/ZhijieGears/finmath/bench/kit"
)

func main() {
	kit.Footprint(map[string]func(map[string]any) any{
		"build-schedules.json": gofinancial.Schedule, "solve-time-values.json": gofinancial.TimeValue,
	})
}
