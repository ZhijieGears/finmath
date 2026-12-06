# finmath

利息与还款计划、计息天数、内部收益率与年化利率、利率换算、折旧与摊销、存货计价、实际利率法与租赁计量。每个操作收一批值（最多 1000 个），按顺序给出每个值的结果；处理不了的值在结果里带 `problem`（`field` 指出哪个字段），不是错误；错误只用于整个请求无法处理的情况。`problem` 的取值随操作增多，调用方遇到不认识的值，按“这个值处理不了”处理。

- 契约：[`contract/openapi.yaml`](contract/openapi.yaml)；清单：[`gear.yaml`](gear.yaml)。
- 各语言的实现都要通过的用例：[`tests/cases/`](tests/cases/)，一个操作一个文件；每个用例是一批里的一项，`params` 是整批共用的参数，`value` 是这一项，其余字段是它的结果，`note` 写出处。
- Go：`github.com/ZhijieGears/finmath`；`finmath.New(dataDir, config)` 实现生成的 `gen.Handler`，`finmath.Open(dataDir, config)` 给出 `http.Handler`。launchpad 在进程内直接调，远程调用用 `gen.Client`，签名相同。
- 单独运行：`gear-finmath serve` 加 `--socket PATH` 或 `--port N`，`--config FILE` 给配置；`/healthz`、`/manifest` 与 `Gear-Timeout` 头来自 [gearkit](https://github.com/ZhijieGears/gearkit)。
- 没有数据包与加载单位：规则与系数在代码里，带版本（下面“规则与版本”）。
- 配置 `limits`：一个值最多算多少，超过的值得到 `over_limit`。`periods`（还款期数、折旧月数、租赁期数，默认 1200，即按月 100 年）、`flows`（内部收益率、年化利率与实际利率法的现金流，计息的日期，默认 10000）、`movements`（一种存货的收发，默认 100000）。

| 操作 | 做什么 |
| --- | --- |
| `yearFractions` | 计息天数：ACT/360、ACT/365F、ACT/365L、ACT/ACT ISDA、ICMA、AFB、NL/365、30/360、30E/360、30E/360 ISDA、30/360 US、Bus/252、1/1，给出天数与精确的年数 |
| `buildSchedules` | 还款计划：等额本息、等额本金、先息后本、到期一次还本付息；多段利率（随基准浮动；利率变了重算月供，或月供不变、调整期限），按期或按实际天数计息，不规则首期，给定还款日 |
| `solveTimeValues` | 复利与年金：FV、PV、PMT、NPER、RATE 的同一方程，期数可为小数 |
| `accrueInterest` | 计息与罚息：在余额、利率与结息日处分段，按段、按日或总额舍入，结息并入本金（复利） |
| `internalRates` | IRR 与 XIRR：定期或带日期的现金流，无解与多解都报出 |
| `annualPercentageRates` | 年化利率：消费信贷指令的 APR（`eu_ccd`，西班牙的 TAE 同一方程）与人民银行公告的复利、单利年化 |
| `convertRates` | 实际、名义、期利率、连续复利、单利与一段期间的利率互换 |
| `depreciate` | 折旧与摊销计划：直线、工作量、双倍余额递减（中国）、porcentaje constante（西班牙）、余额递减（可转直线）、年数总和（可递增），按月，可按会计年度汇总 |
| `compareDepreciation` | 会计与税法两种折旧的差额、暂时性差异与递延税 |
| `costInventory` | 存货计价：先进先出、移动加权平均、月末一次加权平均 |
| `amortiseEffectiveInterest` | 实际利率法的摊余成本表（IFRS 9、企业会计准则第22号） |
| `measureLeases` | 租赁负债与使用权资产：IFRS 16（企业会计准则第21号）、ASC 842 融资租赁与经营租赁 |

功能目录分给这个 Gear 的功能：

- 利息与还款计划：等额本息、等额本金、复利、罚息、随基准利率浮动
- 计息天数规则（ACT/360 等）
- 利率换算：IRR、APR、年化
- 折旧与摊销：直线、加速、税会差异
- 存货计价：先进先出、加权平均
- 实际利率法与租赁计量

每个功能分成哪些部分、依据哪些标准与法规、五类候选找到了什么、比过哪些、选了哪个：[`candidates.yaml`](candidates.yaml)。

## 数与舍入

金额、利率与数量一律是十进制字符串，不用二进制浮点；计算在 34 位有效数字、四舍六入五成双的十进制上做（与 IEEE 754 decimal128 相同），指数超出 ±100 报 `out_of_range`。哪些步骤舍入写在契约里，舍入的位数与方式由请求给，不在 Gear 里定：

- `rounding`（`scale` 与九种方式之一）用于金额：还款计划每期的利息、月供与每期本金；计息按 `round` 选每段、每天（日利息先舍入再乘天数）或只舍入总额；折旧每月是“舍入后的累计 − 上月的累计”，所以任何一段月份（一个使用年度、一个会计年度）加起来都等于它舍入后的总额；存货另有可选的 `unit_cost_rounding` 先舍入单价。
- `rate_rounding`（`places` 与方式）用于求出的利率与期数：方程的根先括出、再求到区间两端舍入后相同为止，所以结果是真值的正确舍入，不是迭代到某个误差就停。
- 每个结果带出计算的细节：还款计划的每一行（日期、所用利率、本金、利息、余额），计息的每一段（起止、天数、余额、利率），带日期现金流的每笔年数，折旧的每期与累计。

合同条款与公司自己的政策都由调用方给，没有默认值；在影响结果的场合必填，缺了的值得到 `missing_field` 并写明字段名（各字段何时必填写在契约里）：舍入；贷款按期还是按天计息、还款频率，多个利率时期中生效的利率从哪天起算、等额本息的月供怎样变；年金在期初还是期末付；带日期的现金流用的计息天数规则；折旧方法、残值、起始规则、余额递减是否转直线、年数总和是否递增、按会计年度汇总时年度的结束月份；租赁的付款频率、期初或期末付、利率是名义还是实际、使用权资产的折旧期数；罚息上浮后的利率；税率。保留默认值的只有不改变金额的选项：`depreciate` 的 `group`（按月或按会计年度列行，金额相同）；`eu_ccd` 的 `time_unit` 默认 `days_leap` 是对指令的解读，不是公司政策。

## 规则与版本

由规则定义、规则又会改的方法，按请求里的日期选当时的版本，结果的 `rules` 写明用了哪一版；日期早于所有版本时报 `no_rules`：

| 方法 | 日期 | 版本 |
| --- | --- | --- |
| `annualPercentageRates` 的 `eu_ccd` | `applicable_on`（合同日期） | 2010-06-11 起 Directive 2008/48/EC annex I；2026-11-20 起 Directive (EU) 2023/2225 annex III（两版的方程与时间单位相同；`time_unit` 不给时按 `days_leap`，即闰年里的天数按 366 天，与 2023/2225 附件三的示例一致） |
| `double_declining_cn` | 资产的 `start` | 2007-01-01 起 企业会计准则第4号—固定资产（2006）应用指南 |
| `declining_balance_es` | 资产的 `start` | 2015-01-01 起 Ley 27/2014 artículo 12.1.b |

其余方法是数学定义（PMT、IRR、复利与单利年化、直线、年数总和），没有版本。

## 用例

`tests/cases/` 由 [`tests/make/`](tests/make/) 生成：一份独立的 Python 实现（标准库的 `decimal` 与 `fractions`，不复用 Go 的代码）按契约算出每个用例的结果，公开的例子另在 `check` 里写明出处给的数字并断言（人民银行公告〔2021〕第3号附件、Excel 与 OpenFormula 的函数示例、ISDA 1998 的计息天数示例、IAS 39 IG B.26、IFRS 16 IE13）。改了契约或用例后重新生成：

```sh
python3 -I tests/make/cases.py
```

计息天数另与 QuantLib 1.44 逐个对照（年数差在 1e-14 以内，天数相同）：

```sh
uv run --no-project --with QuantLib==1.44 python -I tests/make/quantlib_check.py
```

## 候选与选择

服务的需求：launchpad 在同一进程里调，用在贷款、计息、折旧、存货与租赁的单据与报表上，一次请求最多 1000 个值；结果要逐分钱可复核，所以只用精确十进制，舍入由请求定。

用 devkit 的 `gearbench` 量（用法与 `bench/` 的约定见 devkit 的 README），原始输出在 `bench/results/`。对比程序在 [`bench/`](bench/)（单独的模块，候选库不进这个 Gear 的依赖）：`bench/compare/finmath.go` 列出十六个部分，每个部分取一个操作的用例文件（按方法或利率个数筛选）；Go 的候选在 `bench/cand/`，每个把用例的输入交给库、把库的输出写成契约的结果，库没有的方法或参数直接返回、算作不对；`bench/footprint/` 每个候选一个常驻内存程序。别的语言按原生方式量，列在 `bench/native.yaml`：numpy-financial、pyxirr 与 QuantLib（Python 绑定）走 `bench/native/harness.py`，rust_finprim（rust_decimal）在 `bench/finprim/`。计息天数的年数按 1e-15 相对误差比，float64 的候选也能比。

还没有量；读数与结论量过以后写在这里与 `candidates.yaml`。

## 版本

Go 1.27.4。

## 许可证

Apache-2.0。
