package main

import (
	"os"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/finmath"
)

var version = "dev"

func main() {
	os.Exit(gearkit.Main(gearkit.Gear{
		Name: "finmath", Version: version, Manifest: finmath.Manifest, Open: finmath.Open,
	}, os.Args[1:], os.Stdout, os.Stderr))
}
