package main

import (
	"github.com/ZhijieGears/finmath/bench/cand/goxirr"
	"github.com/ZhijieGears/finmath/bench/kit"
)

func main() {
	kit.Footprint(map[string]func(map[string]any) any{"internal-rates.json": goxirr.InternalRate})
}
