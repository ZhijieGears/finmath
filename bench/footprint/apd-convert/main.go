package main

import (
	"github.com/ZhijieGears/finmath/bench/adapt/apd"
	"github.com/ZhijieGears/finmath/bench/footprint/measure"
)

func main() { measure.Run("利率换算", apd.Prepare, apd.Run) }
