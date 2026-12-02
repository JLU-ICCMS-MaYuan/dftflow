# Ubuntu 上的 MgB₂ 超导性质计算

本示例参考 **EPW School 2024 Tutorial Wed.9（Mori）**，使用本机 PBE 赝势和现有结构，按八个基础阶段计算电声耦合与超导能隙，并可选执行第 9 步路径矩阵元与费米面嵌套分析。基础配置文件为 `input.toml`，不是教程的完整 LDA 复现。

## 环境准备

首次使用或更新代码后，在仓库根目录编译；成功后自动覆盖固定命令：

```bash
source "/home/mayuan/bin/dftflow-env.sh"
cd "/home/mayuan/code/dftflow"
bash "scripts/build-native.sh"
```

运行前加载本机环境和产品入口，再检查配置：

```bash
source "/home/mayuan/bin/dftflow-env.sh"
source "/home/mayuan/code/dftflow/scripts/env.sh"
cd "/home/mayuan/code/dftflow/examples/MgB2/ubuntu"
command -v epw_phonon epw_wannier epw_superconductivity
epw_phonon -c "input.toml" --check --json
```

科学程序位于 `/home/mayuan/soft/dftflow-external/bin/`，在 `[programs]` 中逐个指定；结构、赝势和 KPATH 的相对路径以配置文件所在目录为基准。运行前保留 `pp/` 中配置引用的 Mg、B 赝势文件。

本机使用 Slurm `local` 分区、1 节点、12 路 MPI：`[slurm].header` 设置 `--ntasks=12`，`programs.launcher` 为 `mpirun -np 12`，EPW 参数为 `-nk 12`，OMP／MKL 线程均为 1。header 中的 `ulimit -s unlimited` 用于满足 EPW 插值的进程栈需求。

## 参数说明

以下数值对应当前 `input.toml`：

| 参数 | 当前设置 |
| --- | --- |
| SCF k 网格 | 8×8×8 |
| NSCF k 网格／能带数 | 6×6×6／16 |
| PH 模式／粗 q 网格 | index／3×3×3 |
| EPW 粗 k／q 网格 | 6×6×6／3×3×3 |
| EPW 细 k／q 网格 | 12×12×12／6×6×6 |
| 截断能 | 40／320 Ry（波函数／电荷密度） |
| SCF／NSCF 展宽 | mp，0.05 Ry |
| Wannier 函数／初始投影 | 5 个；B:pz 和三个键中心 s |
| 外窗 `dis_win_min/max` | −3.40915530／28.61 eV |
| 冻结窗 `dis_froz_min/max` | −3.40915530／10.4 eV |
| 第 7 步声子 DOS q 网格 | 复用本组细 q 网格 6×6×6 |
| 超导求解 | `task="gap"`、`mode="both"`，iso／aniso |
| 温度／库仑赝势 | 10～55 K，间隔 5 K；μ*=0.05 |

Wannier 使用 `energy_only` 选窗，排除原始带 1～4；表中能窗为相对 QE 能量零点的绝对 eV。当前冻结上界为 10.4 eV，与教程的 8.8 eV 不同。第 8 步启用 Padé，`wscut=0.5 eV`、`nsiter=500`、`conv_thr_iaxis=1e-3`，不执行 Tc 搜索。

这些网格用于本机功能测试，完整计算仍需检查原生收敛、Wannier 拟合及网格收敛；配置检查通过不代表科学验收完成。

## 计算流程

在本目录按顺序执行，每步等待作业完成并核验后再推进，勿一次连续提交所有阶段：

```bash
# 1. SCF 自洽计算
epw_phonon -c "input.toml" --stage scf -s
# 2. 均匀网格 NSCF
epw_phonon -c "input.toml" --stage nscf -s
# 3. 电子能带与 DOS／PDOS
epw_phonon -c "input.toml" --stage electronic -s
# 4. 声子及其色散、DOS
epw_phonon -c "input.toml" --stage phonon -s
# 5. Wannier 化与电子插值比较
epw_wannier -c "input.toml" --stage wannier -s
# 6. 粗网格电声耦合与声子插值比较
epw_wannier -c "input.toml" --stage coarse -s
# 7. 细网格电声耦合
epw_superconductivity -c "input.toml" --stage fine -s
# 8. 各向同性／各向异性超导能隙
epw_superconductivity -c "input.toml" --stage superconductivity -s
```

`-s` 提交 Slurm 作业；第 7 步在同一作业内自动完成细网格、核验和 DOS 绘图；第 8 步保留原有自动收尾。第 6 步生成粗模型后只提交 `phonon-band`，核验后绘制声子色散；第 7 步自动复用本组完整 freq 绘制 DOS 对比，无需额外 EPW 插值。本机每个科学作业使用 12 MPI。已处于 Slurm 分配内时，可将 `-s` 替换为 `-r` 同步运行。

## 第 9 步：路径矩阵元对比与费米面嵌套

本步属于 `epw_wannier`，复用已有 SCF 数据和第 6 步粗模型，不要求先完成第 7、8 步。固定一个初始电子 k，默认 Γ，让声子 q 沿高对称路径变化；QE 直接计算与 EPW 插值矩阵元叠图，EPW 嵌套函数另用独立密 k 网格计算并单独绘图。

[input.toml](input.toml) 已包含第 9 步完整配置，以下命令在本目录执行。EPW 矩阵元和嵌套路径每段各取 20 个间隔，QE 路径每段取 4 个间隔；固定 k=Γ，嵌套电子积分网格为 12³。带／模式配对针对本示例当前 Wannier 模型，更换模型后需重新确认。

```bash
# 检查完整路径配置，不执行科学计算。
epw_wannier -c "input.toml" --stage path-coupling --check
# 准备本阶段脚本，不提交。
epw_wannier -c "input.toml" --stage path-coupling
# 提交：三个科学子任务与收尾自动核验、导出并绘制两张图。
epw_wannier -c "input.toml" --stage path-coupling -s
# 修复失败原因后恢复，只重做失效部分，保留有效分支。
epw_wannier -c "input.toml" --stage path-coupling --resume -s
# 重绘已有数值，不执行科学程序，也不自动补算路径点。
epw_wannier -c "input.toml" --stage path-coupling --plot
```

三个子任务分别为 `epw-g`、`qe-g`、`epw-nesting`。矩阵元按配置带对／模式直接绘制原生 `|g_sym|`，单位 meV；不解析电子能量或声子频率，不核验简并组，不按频率删点或断线，原生零值照画。QE 实线先绘，EPW 虚线后绘。双方保留独立原生采样和真实路径距离，不重采样。嵌套图保留 EPW 原生数值，不自行归一化。

2026-11-21 已用现有完整路径原生日志重新导出并生成两图；QE 39 点、EPW 及嵌套各 183 点保留各自采样。该次出图未新增科学计算，不代表网格收敛。重绘只显示已导出的数据。配置、对象配对和结果边界详见[第 9 步说明](../../../docs/overview/epwflow/path-coupling.md)。

## 结果文件

计算数据保存在本目录的 `run/`：

| 目录 | 内容 |
| --- | --- |
| `run/1.qe-scf/` | SCF |
| `run/2.qe-nscf/` | NSCF |
| `run/3.qe-electronic/` | 电子能带、DOS／PDOS |
| `run/4.qe-phonon-index/` | 声子与后处理 |
| `run/5.epw-wannier/` | Wannier 化与拟合诊断 |
| `run/6.epw-coarse/` | 粗模型与声子插值分支 |
| `run/7.epw-fine/` | 细网格电声耦合 |
| `run/8.epw-superconductivity/` | 超导原生求解 |
| `run/9.epw-path-coupling/` | 路径矩阵元、QE 直接参考与独立密 k 嵌套 |
| `run/epw-state/` | 阶段状态与日志 |
| `run/results/` | 按阶段发布的数据和图表 |

超导分析图位于 `run/results/8.epw-superconductivity/` 下对应参数与方法目录，格式为 SVG／PNG／PDF；具体图表取决于实际生成的原生数据。第 9 步两图位于 `run/results/9.epw-path-coupling/`，文件主名为 `matrix-elements`、`nesting`，另保存已启用子任务的 CSV／JSON 及重绘数据；阶段日志为 `run/epw-state/9.epw-path-coupling.log`。Slurm 成功退出不能代替科学收敛检查。原生计算数据和本机临时验证配置不纳入 Git，第 9 步设置统一保存在 `input.toml`。

## 参考文献

- H. Mori，*Calculations of superconducting Tc*，EPW School 2024，Tutorial Wed.9。
- Phys. Rev. B **87**，024505（2013），Migdal-Eliashberg 理论。

第 9 步若只需要 EPW 矩阵元与费米面 nesting，从 `input.toml` 删除整个 `[stages."9.epw-path-coupling".qe_g]` 表及其参数，`qe_points_per_edge` 也可删除。保留其他第 9 步设置和现有命令即可；两项成功生成两图后阶段完成。当前示例保留 QE 对比参数用于演示，重新加入该段与合法采样即可启用 QE 对比；旧 QE 结果保留，关闭时不进入图中。

## 第 4 步的 EPC、Tc 与元素 λ（0082）

普通第 4 步默认同时生成 PH 和经典 QE EPC。程序在 `run/4.qe-phonon-index/epc-electrons/` 准备一次相容电子网格与 `a2Fsave`，实际网格可能比独立 NSCF 更密，输入和日志均保留。必须在 `[programs]` 显式设置 `lambda_x`，并用 `lambda_args` 配置其独立参数；程序不推导同目录路径。

```toml
[stages."4.qe-phonon-index".tc]
mu_star = [0.1, 0.13, 0.16]
```

省略该段也采用这三组值。逐点 EPC 实体归集到根 `elph_dir/`；各 `tc/mu<值>/elph_dir` 相对链接到 `../../elph_dir`，并独立保存 `lambda.in/out/dat` 和 `alpha2F.dat`。修改 μ* 后沿用相同第 4 步命令，只执行缺少的 Tc 参数组；已有正式 `save/` 只缺 EPC 时，用 `--resume -s` 补相应点，旧声子不重算。

结果目录新增 `tc-vs-smearing` 和 `lambda-by-element`，以及包含全部展宽的 CSV／JSON。第一张图展示原生直接 λ、ωlog 和各 μ* 的 Tc，第二张展示元素 λ 和占比，不选择某档代表值。

```bash
epw_phonon -c "input.toml" --stage phonon --plot
epw_phonon --plot --results "run/results/4.qe-phonon-index"
```

两种重绘均不补算科学数据。显著虚频或无法配对的模式基会明确停止 Tc 后处理，正式声子资料保留。只有 QE 自己已置为零贡献、低于其 20 cm⁻¹ 门的负声学数值噪声才产生单独的 `lambda-input.<q>`；原始文件不改写，适配原因存入图参。小网格用于接口和流程验收，不能据此判断收敛 Tc；本轮具体网格、作业和验证边界见 [0082 验收](../../../docs/specs/0082-epw-phonon-epc-tc/acceptance.md)。
