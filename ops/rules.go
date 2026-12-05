package ops

type version struct {
	from Day
	name string
}

// Rule sets by the day each version applies from (contract annualPercentageRates and depreciate):
// Directive 2008/48/EC article 27 (as corrected, OJ L 207, 2009) and Directive (EU) 2023/2225 articles 47 and 48;
// 企业会计准则第4号—固定资产 (2006) in force from 2007-01-01; Ley 27/2014 disposición final duodécima.
var (
	euCCD             = [...]version{{dayOf(2010, 6, 11), "Directive 2008/48/EC annex I"}, {dayOf(2026, 11, 20), "Directive (EU) 2023/2225 annex III"}}
	doubleDecliningCN = [...]version{{dayOf(2007, 1, 1), "企业会计准则第4号—固定资产（2006）应用指南"}}
	decliningES       = [...]version{{dayOf(2015, 1, 1), "Ley 27/2014 artículo 12.1.b"}}
)

func ruleSet(set string) []version {
	switch set {
	case "eu_ccd":
		return euCCD[:]
	case "double_declining_cn":
		return doubleDecliningCN[:]
	case "declining_balance_es":
		return decliningES[:]
	}
	return nil
}

func rulesOn(set string, d Day) (string, *Fault) {
	name := ""
	for _, v := range ruleSet(set) {
		if v.from <= d {
			name = v.name
		}
	}
	if name == "" {
		return "", fault(ProblemNoRules)
	}
	return name, nil
}
