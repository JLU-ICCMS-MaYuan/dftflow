# 第 4 步配置、目录与结果契约

下面是设计接口。实际配置接入与命令行为在实施验收后更新用户手册。

```toml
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
