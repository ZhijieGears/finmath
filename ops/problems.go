package ops

import "github.com/ZhijieGears/finmath/gen"

// ogen v1.27.0 generates no constants for an x-extensible-enum.
const (
	ProblemNotANumber             gen.ValueProblem = "not_a_number"
	ProblemOutOfRange             gen.ValueProblem = "out_of_range"
	ProblemEndBeforeStart         gen.ValueProblem = "end_before_start"
	ProblemMissingField           gen.ValueProblem = "missing_field"
	ProblemOutsideReferencePeriod gen.ValueProblem = "outside_reference_period"
	ProblemDatesOutOfOrder        gen.ValueProblem = "dates_out_of_order"
	ProblemRatesStartLate         gen.ValueProblem = "rates_start_late"
	ProblemOverLimit              gen.ValueProblem = "over_limit"
	ProblemPaymentBelowInterest   gen.ValueProblem = "payment_below_interest"
	ProblemNoSolution             gen.ValueProblem = "no_solution"
	ProblemNoRate                 gen.ValueProblem = "no_rate"
	ProblemSeveralRates           gen.ValueProblem = "several_rates"
	ProblemNotWholeYears          gen.ValueProblem = "not_whole_years"
	ProblemPerDayUndefined        gen.ValueProblem = "per_day_undefined"
	ProblemInsufficientQuantity   gen.ValueProblem = "insufficient_quantity"
	ProblemNonpositive            gen.ValueProblem = "nonpositive"
	ProblemNoRules                gen.ValueProblem = "no_rules"
)

var Problems = []gen.ValueProblem{
	ProblemNotANumber, ProblemOutOfRange, ProblemEndBeforeStart, ProblemMissingField,
	ProblemOutsideReferencePeriod, ProblemDatesOutOfOrder, ProblemRatesStartLate, ProblemOverLimit,
	ProblemPaymentBelowInterest, ProblemNoSolution, ProblemNoRate, ProblemSeveralRates, ProblemNotWholeYears,
	ProblemPerDayUndefined, ProblemInsufficientQuantity, ProblemNonpositive, ProblemNoRules,
}

type Fault struct {
	Problem gen.ValueProblem
	Field   string
	index   int
}

func fault(p gen.ValueProblem) *Fault         { return &Fault{Problem: p} }
func missing(field string) *Fault             { return &Fault{Problem: ProblemMissingField, Field: field} }
func (f *Fault) problem() gen.OptValueProblem { return gen.NewOptValueProblem(f.Problem) }
func (f *Fault) field() gen.OptString {
	if f.Field == "" {
		return gen.OptString{}
	}
	return gen.NewOptString(f.Field)
}

type Limits struct {
	Periods   int `json:"periods"`
	Flows     int `json:"flows"`
	Movements int `json:"movements"`
}

func DefaultLimits() Limits { return Limits{Periods: 1200, Flows: 10000, Movements: 100000} }
