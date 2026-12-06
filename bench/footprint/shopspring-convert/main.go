package main

import (
	"github.com/ZhijieGears/finmath/bench/adapt/shopspring"
	"github.com/ZhijieGears/finmath/bench/footprint/measure"
)

func main() { measure.Run("利率换算", shopspring.Prepare, shopspring.Run) }
