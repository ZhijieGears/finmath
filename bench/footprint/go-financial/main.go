package main

import (
	"github.com/ZhijieGears/finmath/bench/cand/gofinancial"
	"github.com/ZhijieGears/finmath/bench/kit"
)

func main() {
	kit.Footprint(map[string]func(map[string]any) any{
		"build-schedules.json": gofinancial.Schedule, "solve-time-values.json": gofinancial.TimeValue,
	})
}
