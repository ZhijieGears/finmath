package main

import (
	"github.com/ZhijieGears/finmath/bench/adapt/own"
	"github.com/ZhijieGears/finmath/bench/footprint/measure"
)

func main() { measure.Run("利率换算", own.PrepareConvert, own.Convert) }
