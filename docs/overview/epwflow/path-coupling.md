# 第 9 步：路径矩阵元对比与费米面嵌套

[返回功能总览](README.md) · [九步骤操作指南](epwflow-nine-steps.md) · [规格与验收](../../specs/0078-epw-path-coupling/spec.md)

第 9 步是 `epw_wannier` 的可选阶段 `path-coupling`，默认目标仍为 coarse，旧八阶段配置不要求增加本段。它固定一个可配置的初始电子 k，默认 Γ，让声子 q 沿高对称路径变化；不要求先运行第 7、8 步。

## 三个计算子任务与两张图

- `epw-g` 只读接续第 6 步粗模型，输出原生路径矩阵元。
- `qe-g` 从已有 SCF 保存数据取得独立副本，直接运行 PH 路径响应和矩阵元；所选 k 必须存在于实际电子采样中，不自动回退 Γ 或补算上游。
- `epw-nesting` 读取同一模型，使用独立密 k 网格计算原生双 δ 嵌套函数；不使用矩阵元的单 k 代替积分网格。

一次阶段提交协调三个任务及收尾，自动核验、导出并生成 `matrix-elements` 与 `nesting` 两张图。两侧保留各自原生采样与真实倒空间距离，QE 黑色实线先绘、EPW 彩色虚线后绘；没有序号缩放、重采样或紫色误差标注。高对称点只显示符号。

矩阵元使用原生 `|g_sym|`，单位 meV。其值已对完整简并子空间平方平均后开方；图中允许选择平均组的一个代表，不要求重复画出数值相同的全部组合。程序检查完整原生表、明确打印的带窗、所选对象、打印精度歧义和双方公共点平均空间维数，不自动按同号能带认定同态。虚频和近零模式保留状态并断开无效曲线。

嵌套图保留原生数值，不自行除以态密度、归一化或换算单位。原生日志中的 `[Adimensional]` 标签原样留在数值包和图注，图轴明确是原生原始值，不以该标签证明数学上无量纲。

## 配置与执行

完整输入仍需现有八阶段参数。新增段的可复制示例见 [MgB₂ 第 9 步附加配置](../../../examples/MgB2/ubuntu/stage9.example.toml)；它不是可单独作为 `-c` 输入的完整文件。

workflow 必须明确三种路径采样、费米来源、`band_pairs` 和 `mode_pairs`。k 使用晶体倒格坐标；原生 PH 打印笛卡尔坐标，EPW 矩阵元及嵌套打印晶体坐标，程序分别核验并恢复同一物理路径。

`fermi_source="f2"` 实际读取第 2 步 XML 的费米能；还可显式选择粗模型记录 `coarse`、SCF XML `scf` 或两个 EPW 调用各自提供 `fermi_energy` 的 `explicit`。第 9 步不修改既有 Wannier 子空间，也不允许 QE 调用单独覆盖 `amass` 造成两侧质量不同。

```bash
epw_wannier -c "input.toml" --stage path-coupling --check
epw_wannier -c "input.toml" --stage path-coupling
epw_wannier -c "input.toml" --stage path-coupling -s
epw_wannier -c "input.toml" --stage path-coupling --resume -s
epw_wannier -c "input.toml" --stage path-coupling --plot
```

检查或准备不执行科学程序；一次 `-s` 完成计算后的核验及自动绘图。有效分支独立保留，恢复只重做失效项；图失败保留科学数据，显式 `--plot` 重试，不自动反复出图。更改比较曲线选择时，可用完整既有原生表重新导出并更新图，不为显示选择重算有效科学数据。

## 文件与接续边界

科学目录为 `9.epw-path-coupling/{epw-g,qe-g,epw-nesting}/`，每项保存自己的输入、合并 `.out`、脚本、Slurm 日志和 `.jobs`。阶段与子任务状态进入 `epw-state/9.epw-path-coupling.log`。模型仍只有第 6 步一份，各分支可写临时目录独立，原生 q 筛选由 EPW 自己产生。

结果在 `results/9.epw-path-coupling/`：三份数值 CSV／JSON，以及 `matrix-elements`、`nesting` 两图和必要重绘数据。图像使用 `[plot].formats`，分别报告格式成功或失败；重绘只消费保存数据，不要求原科学程序、结构或模型在线。

生成中的模型、活动／未知作业不得覆盖或重复提交；第 6 步写模型与第 9 步读模型双向保护。只检查直接输入，不递归核验上游；密度和原始波函数不检查内容、大小、存在性或集合，复制与原生 I/O 照常处理。

## 已取得的真实验证

2026-11-20，现有 MgB₂ 数据的 Γ–M 小规模验证通过：QE 7.5 直接计算两个 q 点，EPW 6.1 路径矩阵元与嵌套各计算三个点；电子积分网格为 12³，三个科学任务各使用 12 MPI、OMP／MKL 为 1。模型和 SCF／NSCF 来源复用，未重新执行第 1～8 步科学命令。

所选声明为 QE `(7,7)` 对 EPW `(3,3)`、排序模式 8。Γ 点 `|g_sym|` 分别为 332.1137829 与 332.2289825 meV，M 点分别为 182.0402474 与 167.7855014 meV。导出 2592 条 QE 和 675 条 EPW 记录，两图的 SVG／PNG／PDF 均生成。它证明本次原生执行、解析和交付通过，不证明粗网格、Wannier 拟合、嵌套积分或整个高对称路径已经收敛；路径中点没有新的 QE 直接参考，不能凭连线推断误差。
