# MgB₂ 的 Mori 讲义复现

本算例对应 2024 EPW School Tutorial Wed.9 第 16～25 页的各向异性 FSR 练习。入口为本目录的 [input.toml](input.toml)，运行数据写入 `run/`。晶胞和原子坐标来自讲义，使用 QE 源码附带的 MgB₂ LDA 赝势。

## 赝势来源

从仓库已检出的 QE 源码复制两份赝势到本目录的 `pp/`。以下命令从本目录执行。

```bash
mkdir -p "pp"
cp -n "../../../../external/q-e/EPW/examples/mgb2/pp/Mg.pz-n-vbc.UPF" "pp/"
cp -n "../../../../external/q-e/EPW/examples/mgb2/pp/B.pz-vbc.UPF" "pp/"
sha256sum "pp/Mg.pz-n-vbc.UPF" "pp/B.pz-vbc.UPF"
```

| 赝势 | 类型与价电子 | SHA-256 |
| --- | --- | --- |
| [Mg.pz-n-vbc.UPF](https://github.com/QEF/q-e/blob/qe-7.3.1/EPW/examples/mgb2/pp/Mg.pz-n-vbc.UPF) | PZ-LDA，NC，Mg 2 价电子 | `5357982ec1f8139c2cde411073103f9b33d5482a45e2401bcf1b8aea228db076` |
| [B.pz-vbc.UPF](https://github.com/QEF/q-e/blob/qe-7.3.1/EPW/examples/mgb2/pp/B.pz-vbc.UPF) | PZ-LDA，NC，B 3 价电子 | `eb7aa71704ded328f1c78b2e16b630d14fc97d688b0b23b51a56d541c97e1f31` |

已比对 QE 7.3.1 源码中的上述文件、本地 EPW 6.1 源码副本和历史 MgB₂ LDA 算例，三处逐字节一致。QE 官网赝势库的同名下载文件具有不同的 SHA-256。讲义正文只列赝势文件名，教学压缩包中的文件未直接取得。

## 参数核对

| 项目 | 讲义 | 本配置 |
| --- | --- | --- |
| 晶体与质量 | 六方 `ibrav=4`，`a=5.8260252227888` Bohr、`c/a=1.1420694129095`，Mg/B 质量 24.305/10.811 | 同一晶胞和分数坐标，由 POSCAR 交给 QE，程序写出显式晶格矢量 |
| SCF 与 NSCF | 40 Ry，MP 展宽 0.05 Ry，`conv_thr=1e-9` Ry，Davidson，`mixing_beta=0.7` | 一致。讲义正文 SCF 写 12³，展示输入写无偏移 8³，本例采用 8³。NSCF 为 Γ 中心 6³、216 点、16 带。显式填写 `ecutrho=160` Ry，对应 QE 对这组 NC 赝势的默认倍率 |
| 声子 | q=3³、`tr2_ph=1e-16`，单次网格运行 | 同网格和阈值，采用不拆 q 的模式。工作流另做 q2r、声子谱与 DOS |
| Wannier | 5 个函数，B:pz 和三个键心 s，500 次局域化，`dis_froz_max=8.8` eV | 一致，使用全部 16 条原始带作为输入，保留工作流显式的 Wannier90 收敛控制与出图参数 |
| EPC 网格及展宽 | 粗 k/q 为 6³/3³，细 k/q 为 40³/20³，`mp_mesh_k=true`，`fsthick=0.4` eV，`degaussw=0.1` eV，`degaussq=0.5` meV | 一致。DFTFlow 将 Wannier、粗插值、细网格写盘和求解分阶段执行，并在所有 EPW 输入中显式开启 `use_ws=true`。讲义输入没有设置该字段 |
| 能隙 | 各向异性 FSR，虚频轴及 Padé，`muc=0.05`，`wscut=0.5` eV，500 次，`conv_thr_iaxis=1e-3`，10～55 K、间隔 5 K | 一致，用显式温度列表。保留 iso 配置供独立对照，默认执行 aniso。Padé 比例和 Broyden 参数按 EPW 6.1 原生默认值填写。DFTFlow 显式使用初始能隙 `gap_edge=0.01` eV，讲义未填写 |
| 费米面文件 | `fermi_plot=true` 生成 `.cube` 和 `.frmsf` | 第 7 步显式开启 `fermi_plot=true`，输出位于 `run/7.epw-fine/` |
| 程序与调度 | QE 7.3.1 / EPW 5.9a，Stampede3 的 `ibrun`，PH 作业 24 MPI、EPW 作业 48 MPI | 候选配置使用曙光 `amd7513` 分区、单节点统一 48 MPI，PW/PH 为 6 pools，EPW 为 48 pools。使用曙光现有的 QE 7.6／EPW 6.1 和 Intel oneAPI 安装 |

## 集群执行

从本目录执行，配置已指向曙光现有的 QE／EPW 与 Intel MPI 环境。

```bash
source "../../../../scripts/env.sh"
epw_phonon -c "input.toml" --stage scf --check --json
epw_phonon -c "input.toml" --stage scf -s
```

其余阶段依次为 NSCF、QE 电子、QE 声子、Wannier、粗网格、细网格和各向异性能隙。逐阶段验收方法见 [现有 EPW 工作流说明](../run/epwflow/README.md)。温度范围是讲义的输入，实际收敛到的温度以原生输出为准。
