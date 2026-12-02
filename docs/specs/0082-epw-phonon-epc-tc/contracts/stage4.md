# 第 4 步配置、目录与结果契约

下面是设计接口。实际配置接入与命令行为在实施验收后更新用户手册。

```toml
[programs]
lambda_x = "/path/to/lambda.x"
lambda_args = []

[stages."4.qe-phonon-index".tc]
mu_star = [0.1, 0.13, 0.16]
```

省略列表采用上述三项。μ* 目录不带 k 或 q 网格后缀。具体原生参数从第 4 步科学输入和归集记录得到，独立记录电子展宽与以 THz 为单位的谱展宽。不同 PH 模式共用相同参数组规则。

```text
run/
├── 4.qe-phonon-index/
│   ├── q/q0001/elph_dir/         # ph.x 原始逐点文件，归集完成前保留
│   ├── save/                    # 正式声子数据
│   ├── elph_dir/                # 实体复制，按全局 q 命名，并保存投影
│   │   ├── elph.inp_lambda.1
│   │   ├── elph.inp_lambda.2
│   │   └── a2Fq2r.51.2         # 同一展宽编号，末段是全局 q
│   └── tc/
│       ├── mu0.1/
│       │   ├── elph_dir -> ../../elph_dir
│       │   ├── lambda.in
│       │   ├── lambda.out
│       │   ├── lambda.dat
│       │   └── alpha2F.dat
│       ├── mu0.13/
│       └── mu0.16/
└── results/4.qe-phonon-index/
    ├── phonon.*
    ├── tc-vs-smearing.*
    └── lambda-by-element.*
```

例如 `coords` 模式下，全局 q=2 的源文件 `q/q0002/elph_dir/elph.inp_lambda.1` 被复制成根目录的 `elph_dir/elph.inp_lambda.2`。同一规则应用于 `a2Fq2r` 的末尾 q 后缀，保持档编号并核对源文件内实际 q。先发布完整 EPC 数据和映射清单，再清理分点目录。根目录产物均在分点目录之外且不依赖其中的路径。

`lambda.in` 列出的逐点 EPC 路径供 QE 从本组相对目录读取。每组单独调用原生程序并核验标准输出与两份原生表。相同输入只改变 μ* 时，`lambda.dat` 和 `alpha2F.dat` 可以一致，仍分别保留在自己的参数目录。采用现有第 4 步绘图发布入口保存图和重绘所需数据。缺失或不合格的 EPC 由任务状态具体暴露，既有 PH 结果仍保持其原有归属和可读性。

## 已实现的输入适用性约定

第 4 步的 `epc-electrons/` 保存一次共同电子任务。其 `completed.json` 记录实际相容网格、带数和原生 `a2Fsave`。共同电子任务和逐点 EPC 的身份不含 μ*。

根 `elph_dir/collection.json` 保存全局／局部编号、q 星权重、原生逐模 λ、各元素质量加权权重和归集文件身份。`tc/mu<值>/elph_dir` 为 `../../elph_dir`，没有 `shared/`。

归集的 `elph.inp_lambda.<q>` 始终保留原生字节。只有符合[数值噪声适用性条件](../research.md)的零贡献模式，才额外产生 `lambda-input.<q>`；`lambda.in` 对相应点读取该派生文件，其余点直接读取原生文件。`qe-epc.plot.json` 保存 `zero_coupling_noise` 记录，原始负 w² 和原因可复查。显著虚频或任何非零 λ 的负 w² 均不能进入原生 Tc。

图参和 `qe-epc.csv` 包含全部电子展宽的原生直接 λ、谱积分 λ、ωlog、元素 λ／占比与各 μ* 的 Tc。`tc-vs-smearing` 为三面板，`lambda-by-element` 包含绝对贡献和百分比。重绘只读取已保存数据，不启动 PW、PH 或 `lambda.x`。

`programs.lambda_x` 必须显式配置，`lambda_args` 独立传给该程序。即使 `ph.x` 同目录存在可执行文件也不会推导使用；未配置时报告 `programs.lambda_x`。此约定与全部后处理程序的路径规则一致。
