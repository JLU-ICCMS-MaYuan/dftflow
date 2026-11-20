# Ubuntu 上的 MgB₂ 超导性质计算

本示例参考 **EPW School 2024 Tutorial Wed.9（Mori）**，使用本机 PBE 赝势和现有结构，按八阶段流程计算电声耦合与超导能隙。配置文件为 `input.toml`，不是教程的完整 LDA 复现。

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
| 第 6 步声子 DOS q 网格 | 12×12×12 |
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

`-s` 提交 Slurm 作业；第 7／8 步原生任务结束后，重复相同命令核验并推进。第 6 步生成粗模型后，独立提交 `phonon-band` 和 `phonon-dos` 重读分支，完成后自动核验与绘图；本机每作业申请 12 CPU，分支通常排队运行。已处于 Slurm 分配内时，可将 `-s` 替换为 `-r` 同步运行。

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
| `run/epw-state/` | 阶段状态与日志 |
| `run/results/` | 按阶段发布的数据和图表 |

超导分析图位于 `run/results/8.epw-superconductivity/` 下对应参数与方法目录，格式为 SVG／PNG／PDF；具体图表取决于实际生成的原生数据。Slurm 成功退出不能代替科学收敛检查。Git 仅跟踪本目录的 `input.toml` 和本文档。

## 参考文献

- H. Mori，*Calculations of superconducting Tc*，EPW School 2024，Tutorial Wed.9。
- Phys. Rev. B **87**，024505（2013），Migdal-Eliashberg 理论。
