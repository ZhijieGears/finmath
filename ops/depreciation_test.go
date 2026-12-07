package ops

import (
	"context"
	"testing"
	"time"

	"github.com/ZhijieGears/finmath/gen"
)

func TestDepreciateRejectsALifeOfNoMonths(t *testing.T) {
	req := &gen.DepreciationRequest{Rounding: gen.Rounding{Scale: 2, Mode: gen.RoundingModeHalfUp}, Values: []gen.DepreciationRequestValuesItem{{
		Cost: "1000", Start: time.Date(2026, 1, 10, 0, 0, 0, 0, time.UTC),
		Method: gen.DepreciationMethod{
			Kind: gen.DepreciationMethodKindStraightLine, LifeMonths: 0, Salvage: gen.NewOptDecimal("0"),
			StartRule: gen.NewOptDepreciationMethodStartRule(gen.DepreciationMethodStartRuleNextMonth),
		},
	}}}
	r := Depreciate(context.Background(), req, DefaultLimits())[0]
	if r.Problem.Value != ProblemNonpositive || r.Field.Value != "life_months" {
		t.Errorf("got %+v, want nonpositive life_months", r)
	}
}
