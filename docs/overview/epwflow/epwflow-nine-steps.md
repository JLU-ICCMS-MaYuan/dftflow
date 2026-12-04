# epwflow 九步骤操作与执行流程指南

本文按步骤说明输入文件、代码执行流程、文件存储与含义、续算方法和绘图方法。适用于 `schema_version = 2`、`layout = "numbered"` 的编号工作区；核对日期为 2026-11-20。

**说明范围**：第 1～8 步保留原整理时的实现核对与边界；第 9 步已按 2026-11-21 的当前实现、固定入口安装及已有完整路径出图证据更新。第 9 步绘图验证不证明真实 QE／EPW 网格收敛。第 8 步原整理时的自动收尾缺口仍单独注明，不以第 9 步更新推定其他阶段已经改变。

当前功能总入口见 [EPW 总览](README.md)，绘图参数、五类超导图的物理含义与格式边界见[绘图使用指南](epwflow-plotting.md)。

## 目录

- [共用约定与依赖](#共用约定与依赖)
- [第 1 步：SCF 基态](#第-1-步scf-基态)
- [第 2 步：NSCF 完整均匀网格](#第-2-步nscf-完整均匀网格)
- [第 3 步：QE 电子能带与态密度](#第-3-步qe-电子能带与态密度)
- [第 4 步：QE 声子与响应势](#第-4-步qe-声子与响应势)
- [第 5 步：Wannier 拟合与电子比较](#第-5-步wannier-拟合与电子比较)
- [第 6 步：粗网格模型与声子比较](#第-6-步粗网格模型与声子比较)
- [第 7 步：细网格矩阵元与谱](#第-7-步细网格矩阵元与谱)
- [第 8 步：超导求解](#第-8-步超导求解)
- [第 9 步：路径矩阵元与嵌套](#第-9-步路径矩阵元与嵌套)
- [遇到中断时如何选择命令](#遇到中断时如何选择命令)
- [维护与验证边界](#维护与验证边界)

## 共用约定与依赖

### 路径与输入

下文在配置所在目录执行命令，假设配置名为 `input.toml`、`work_dir = "run"`。文件树中的 `P` 代表实际 `prefix`，`G` 代表实际参数组，尖括号是说明占位符，不能直接当作文件名。省略号表示同类文件，不是完整目录枚举；原生程序还可能按版本和开关产生附加文件。

用户维护的共同输入为：

- `input.toml`：阶段原生参数、`workflow`、程序路径／参数、绘图设置，以及 `[slurm].header`。
- `structure` 指向的结构文件，例如 `POSCAR`：晶格、元素和原子坐标。
- `pseudos` 或物种配置所指的赝势：保持用户指定的文件，不自动替换模型。
- `kpath` 指向的高对称路径，例如 `KPATH.in`：第 3～6 步比较和第 9 步路径诊断使用；不作为 DOS 积分网格。
- `programs.environment_script` 指向的环境脚本，以及各程序显式路径：运行时加载；每个程序使用自己的配置，不按同目录猜测。

相对路径以输入配置的目录为基准。阶段执行时生成原生 `.in`，它才是科学程序实际读取的输入；用户通常修改源 TOML 后重新调用公开命令，不修改已登记的活动脚本或冻结输入。

### 状态、日志和交接

```text
run/
├── epw-state/
│   ├── 0000-config.toml、0001-config.toml、…
│   ├── 1.qe-scf.log、…、8.epw-superconductivity.log
│   └── 9.epw-path-coupling.log       # 启用第 9 步时
├── 1.qe-scf/、…、9.epw-path-coupling/
└── results/<阶段名>/
```

`epw-state/` 中的编号 TOML 保存读入的原文配置版本，阶段 `.log` 保存配置关联、子任务、检查点和问题；各阶段同名 `.jobs` 保存子任务与 Slurm 作业号。`.jobs` 不是续算脚本，也不能单独证明科学完成。

原生 `.in` 是实际输入，`.out` 是科学程序输出，`.sh` 是提交或阶段执行脚本，`slurm-<功能>.log` 是调度日志。新原生任务将 stdout／stderr 合写到相应 `.out`；历史分离日志仍按原契约读取。不要把某个历史 `.err` 一概当作可删文件。

`results/` 保存图片和各类图实际需要的轻量数值或图参，不等于完整计算备份。编号工作区不以统一的根 `index.json`／各阶段 `manifest.json` 作为所有步骤的必需状态；第 8 步等组件仍有自己的结构化结果文件。不能为“修复状态”手工新建或改写这些记录。

电荷密度与原始波函数仍按原生程序需要复制或链接、读取，但不参与存在性、大小、非空、文件集合或哈希预检；XML、输入、日志、赝势、收敛与其他产物的必要检查保留。实际复制或读取错误正常报告。

### 九步依赖与公共执行入口

编号是职责顺序，不表示必须串行执行全部九步。第 4 步直接依赖 SCF，第 5 步直接使用 NSCF，电子比较还读取第 3 步；第 9 步是第 6 步模型旁的独立诊断，不要求第 7／8 步。指定阶段不会递归补算上游，缺少直接输入会停止并报告路径。

![九步骤依赖总图](assets/epwflow-nine-steps/overview.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    U["结构、赝势、input.toml"] --> S1["1 SCF"]
    S1 --> S2["2 完整均匀 NSCF"]
    S1 --> S4["4 PH 响应、归集、q2r 与 matdyn"]
    S2 --> S3["3 QE 路径能带、DOS 与 PDOS"]
    S2 --> S5["5 Wannier 拟合"]
    S3 --> E5["5 电子比较与绘图"]
    S5 --> E5
    S2 --> S6["6 粗网格 EPC 模型"]
    S4 --> S6
    S5 --> S6
    S4 --> P6["6 声子比较与绘图"]
    S6 --> P6
    S6 --> S7["7 细网格矩阵元、α²F 与 λ"]
    S7 --> S8["8 iso／aniso 原生超导求解"]
    S1 --> S9["9 固定 k 的矩阵元与密 k 嵌套"]
    S6 --> S9
    K["KPATH.in：物理路径"] -.-> S3
    K -.-> S5
    K -.-> S4
    K -.-> P6
    K -.-> S9
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

三个公开程序分别管理第 1～4、5～6／9、7～8 步。普通命令默认目标为 phonon、coarse、superconductivity；本手册均显式指定 `--stage`。

不带 `-s`／`-r` 时准备当前就绪脚本，不开始计算；`-s` 按该阶段的调度模型提交；`-r` 在已有 Slurm 分配内运行。`--check` 不提交科学任务，但普通配置入口可能保存原文版本。配置检查、生成脚本、提交成功、科学核验完成和绘图成功是五个不同状态。

以下各图保留该阶段的任务分支、复用判定和错误出口，公共的配置解析、活动／未知任务检查、配置版本登记、并行预检和原生任务记录由上述入口统一执行。灰色表示现有流程。本次没有修改程序，因此不虚构“修改前有问题／修改后已修复”的左右对照；图中的第 8 步待核验边界保留为当前流程。

Ubuntu 本机科学计算使用 12 MPI、EPW 单 image 的 `-nk 12`，OMP／MKL 线程为 1；Slurm 资源由 `[slurm].header` 显式申请，MPI 参数由 launcher／程序参数设置。其他主机沿用自身配置，不把这些数量用于串行绘图或配置检查。

## 第 1 步：SCF 基态

### 输入文件

读取共同结构、赝势和 `[stages."1.qe-scf"]`，生成 `1.qe-scf/scf.in`。`pw.x` 读取该文件，执行自洽迭代。此步不依赖既有 NSCF、PH 或 Wannier 结果。

### 代码执行流程

![第 1 步执行流程图](assets/epwflow-nine-steps/step-01.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["program → workspace／native_workspace：选择 scf"] --> B{"当前 SCF 结果可复用？"}
    B -->|是| V["重新检查 SCF 日志、总能与 XML"]
    B -->|否或显式重算| C["qe_data::scf::run_scf：生成 scf.in 与工作 out"]
    C --> D["execution::run：pw.x"]
    D --> E{"退出、收敛、总能和 XML 有效？"}
    E -->|否| X["记录科学失败，停止"]
    E -->|是| F["save::snapshot：编号布局使用本阶段 out"]
    F --> H["band_ranges：从 XML 统计逐带范围并绘图"]
    V --> H
    H --> I{"图片生成成功？"}
    I -->|是| J["发布 results/1.qe-scf，记录绘图状态"]
    I -->|否| Y["记录绘图错误，保留 SCF 科学结果"]
    J --> G["阶段核验与科学完成状态登记"]
    Y --> G
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[工作区调度](../../../epwflow/src/foundation/workspace.rs)、[SCF](../../../epwflow/src/qe_data/scf.rs)、[范围图](../../../epwflow/src/foundation/band_ranges.rs)。

### 文件存储与含义

```text
1.qe-scf/
├── scf.in、scf.out、stage-scf.sh、slurm-scf.log
├── out/P.save/data-file-schema.xml
├── out/P.save/<原生密度、波函数及其他数据>
└── 1.qe-scf.jobs
results/1.qe-scf/
└── scf-band-ranges.{png,svg,json}
```

`scf.out` 提供收敛和最终总能证据；XML 提供结构、采样、本征值和费米能等元数据；`out/` 是下游取得基态数据的来源。编号布局不额外创建第二份 `scf/snapshot/` 保存树。

### 执行与续算

```bash
epw_phonon -c "input.toml" --stage scf -s
```

再次执行同一命令可检查并复用相容结果；原生任务退出后可用它归集核验。修复失败后若明确需要重算 SCF，才使用以下命令：

```bash
epw_phonon -c "input.toml" --stage scf --resume -s
```

**此组合会强制覆盖已退出的 SCF 结果、开始新批次，不是仅补图。** 活动或提交回执未知的作业不能覆盖；也不承诺从某次 SCF 迭代精确接着算。

### 绘图方法

```bash
epw_phonon -c "input.toml" --stage scf --plot
```

只从已有 XML 生成逐带 min/max、跨费米带、窗口和冻结态数诊断，不运行 PW。仅保留结果目录时也可读取 `scf-band-ranges.json` 重绘，见文末通用命令。

## 第 2 步：NSCF 完整均匀网格

### 输入文件

读取 `[stages."2.qe-nscf"]` 和第 1 步 `out/` 基态数据，生成 `2.qe-nscf/nscf.in`。`K_POINTS = [A,B,C]` 展开为与 `kmesh.pl` 一致的完整均匀晶体坐标点表；不是 SCF 的对称约化点表，也不是高对称路径。

### 代码执行流程

![第 2 步执行流程图](assets/epwflow-nine-steps/step-02.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["选择 nscf，读取直接 SCF 来源"] --> B{"已有结果可复用？"}
    B -->|否| C["save::stage_ground_state：准备独立电子工作目录"]
    C --> D["QeSettings::nscf_input：展开完整均匀网格"]
    D --> E["execution::run：pw.x，输入 nscf.in"]
    E --> F["nscf::verified_states：核对输入点表、输出 nks、点序、权重与带数"]
    B -->|是| F
    F --> G{"原生日志、XML 与采样有效？"}
    G -->|否| X["报告具体输入或 XML 问题，保留现场"]
    G -->|是| I["band_ranges：绘制 NSCF 范围与窗口预览"]
    I --> J["写 results/2.qe-nscf；图失败独立报告"]
    J --> H["阶段核验与科学完成状态登记"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[NSCF 执行与采样核验](../../../epwflow/src/qe_data/nscf.rs)、[电子数据交接](../../../epwflow/src/qe_data/save.rs)。

### 文件存储与含义

```text
2.qe-nscf/
├── nscf.in、nscf.out、stage-nscf.sh、slurm-nscf.log
├── out/P.save/data-file-schema.xml
├── out/<完整均匀网格电子态的原生数据>
└── 2.qe-nscf.jobs
results/2.qe-nscf/
└── nscf-band-ranges.{png,svg,json}
```

XML 的本征值、k 点顺序和权重用于 Wannier 选窗、DOS 和接续。原始波函数按需供 Wannier／投影程序读取，但不参与预检。NSCF 范围图是该均匀采样的统计，不是路径能带。

### 执行与续算

```bash
epw_phonon -c "input.toml" --stage nscf -s
epw_phonon -c "input.toml" --stage nscf --resume -s
```

第一条用于首次执行或正常归集复用；第二条用于修复失败后的恢复。若 PW 改变了实际点数或点序，按报错在源配置中显式使用 `calculation = "bands"` 后恢复 NSCF；仍然调用 `pw.x`，不是改为 `bands.x`，程序不会自行改模式。

### 绘图方法

```bash
epw_phonon -c "input.toml" --stage nscf --plot
```

读取已有 NSCF XML 原位更新范围图，不重新运行 NSCF；最终选窗以 NSCF 数据和第 5 步实际模型为准。

## 第 3 步：QE 电子能带与态密度

### 输入文件

使用第 1 步基态、第 2 步均匀网格电子态、`KPATH.in`，以及 `3.qe-electronic` 主段和 `.bands`、`.dos`、`.projwfc` 用途子段。路径 PW 生成 `qe_eband/eband.in`，随后生成 `elebanddata.in`；DOS 分支生成 `qe_eledos/eletdos.in` 和 `projwfc.in`。

### 代码执行流程

![第 3 步执行流程图](assets/epwflow-nine-steps/step-03.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["electronic_parallel::prepare：检查两个分支的检查点"] --> B["提交缺失 qe_eband 分支"]
    A --> C["提交缺失 qe_eledos 分支"]
    B --> D{"路径 PW 已成功且相容？"}
    D -->|否| E["SCF 基态工作数据 → pw.x bands：eband.in"]
    D -->|是| F["复用路径 PW XML"]
    E --> F
    F --> G["立即生成 electronic-band-ranges"]
    G --> H["已有 bands 检查点则复用，否则 bands.x：elebanddata.in"]
    C --> I["读取 NSCF；已有 DOS 则复用，否则 dos.x：eletdos.in"]
    I --> J["已有有效投影则复用，否则 projwfc.x：projwfc.in"]
    J --> K["核验投影并汇总元素 PDOS"]
    H --> L["afterany 收尾：逐分支核验，不能只凭依赖退出认定成功"]
    K --> L
    L --> M{"所需分支有效？"}
    M -->|否| X["保留成功子任务，报告失败，等待显式恢复"]
    M -->|是| N["绘制近费米与全能窗组合图，登记交付"]
    N --> O["图失败单独记录，保留科学检查点"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

`-s` 提交两个独立分支和收尾；已有分配内的 `-r` 按资源顺序执行分支。代码入口：[分支调度](../../../epwflow/src/foundation/electronic_parallel.rs)、[PW／bands／DOS 检查点](../../../epwflow/src/foundation/workspace_electronic.rs)、[PDOS](../../../epwflow/src/foundation/workspace_pdos.rs)。

### 文件存储与含义

```text
3.qe-electronic/
├── qe_eband/
│   ├── qe_eband.sh、slurm-qe_eband.log
│   ├── eband.in、eband.out、out/P.save/data-file-schema.xml
│   ├── elebanddata.in、elebanddata.out
│   └── P_band、P_band.gnu
├── qe_eledos/
│   ├── qe_eledos.sh、slurm-qe_eledos.log
│   ├── eletdos.in、eletdos.out、P.tdos
│   └── projwfc.in、projwfc.out、P.pdos*、atomic_proj.xml（若生成）
├── electronic.sh
└── 3.qe-electronic.jobs
results/3.qe-electronic/
├── electronic-band-ranges.{png,svg,json}
├── electronic.png、electronic-from-lowest-to-highest.png
└── electronic*.json、electronic*.csv（相应绘图数值与图参）
```

`P_band*` 是路径带能，`P.tdos` 是均匀网格总 DOS，`P.pdos*` 是原生原子／轨道投影；它们不能互相替代。元素 PDOS 由真实投影归并，当前限于受支持的非磁标量路径。DOS／投影使用 NSCF 来源，不重新做均匀网格 SCF。

### 执行与续算

```bash
epw_phonon -c "input.toml" --stage electronic -s
epw_phonon -c "input.toml" --stage electronic --resume -s
```

恢复复用成功分支；例如 `bands.x` 失败不应使已核验路径 PW 重算，投影失败也不应清除已有总 DOS。活动或未知作业先核对，禁止重复提交。

### 绘图方法

```bash
epw_phonon -c "input.toml" --stage electronic --plot
```

从已有组合图参或保存的电子数值重绘两张组合图，并尝试范围诊断。近费米范围由 `[plot]` 控制；全能窗图显示 QE 路径全部能级。纯重绘不运行缺失的 projwfc，不会从 TDOS 构造元素投影。

## 第 4 步：QE 声子与响应势

### 输入文件

读取第 1 步基态和所选 `4.qe-phonon-nosplit`／`index`／`coords` 阶段配置；q2r、色散和 DOS 分别读取该阶段对应子段，色散读取 `KPATH.in`。PH 的直接电子来源是 SCF，不需要重新进行一次 SCF。

`nosplit` 使用阶段根 `ph.in`；`index`／`coords` 使用 `init/ph_init.in` 和 `q/qNNNN/ph.in`。init 确定真实不可约 q 列表，不能从目录数量猜测完整性。

### 代码执行流程

![第 4 步执行流程图](assets/epwflow-nine-steps/step-04.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["选择 PH 模式，检查已归集响应或外部导入绑定"] --> B{"输入来源"}
    B -->|已有 PH save| R["核验直接响应数据，复用 PH"]
    B -->|显式导入| IM["phonon_import：只读核对来源，必要时转换并归集"]
    B -->|新算 nosplit| N["ph.x：一个完整 q 网格任务"]
    B -->|新算 index／coords| I["ph_init：生成 dyn0 与真实不可约 q 列表"]
    I --> Q["逐 q 独立任务；已成功 q 复用，缺失或失败 q 按规则执行"]
    Q --> C["依赖所有 q 成功的 collect"]
    N --> V["collect_ph：核验 q、动力学矩阵、dvscf 与扰动映射"]
    C --> V
    IM --> V
    V --> SV["规范化并归集 save/，保留正确全局 q 编号"]
    SV --> R
    R --> QR["q2r：q2r.in → P.fc.xml；已有成功后处理则复用"]
    QR --> MB["matdyn：matdyn_phband.in → 路径频率与标签"]
    MB --> MD["matdyn：matdyn_phdos.in → 总量／原子 DOS"]
    MD --> P["核验、汇总元素 DOS、绘制 phonon.png 并登记"]
    V -->|数据无效| X["停止；不混用不同模式来源"]
    QR -->|失败| Y["保留已成功 PH／save，只恢复失败后处理"]
    MB -->|失败| Y
    MD -->|失败| Y
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

未设置 `groups` 时，`-s` 下 index／coords 为 init、逐 q、collect 独立分配，init 成功后自动提交 q 和 collect；`-r` 的分配内路径可按顺序执行。 设置 `groups` 后改为固定分组：初始化复用第一组分配，其余组独立提交，每组顺序执行 q；最后完成的组内执行归集，避免额外等待作业占用名额。详见[分组配置与恢复](native-stage-config.md#声子-q-点分组)。代码入口：[PH 原生执行](../../../epwflow/src/qe_data/phonon.rs)、[逐 q 调度](../../../epwflow/src/qe_data/phonon_parallel.rs)、[响应归集](../../../epwflow/src/qe_data/collect_ph.rs)、[q2r／matdyn 后处理](../../../epwflow/src/foundation/workspace_science.rs)。

### 文件存储与含义

```text
4.qe-phonon-<模式>/
├── ph.in、ph.out                         # nosplit
├── init/ph_init.{in,out,sh}              # index／coords
├── q/qNNNN/ph.{in,out,sh}                # index／coords，各自含工作 out/
├── collect/collect.sh、phonon-qpoints.json  # 独立 q 调度与恢复状态
├── save/
│   ├── P.dyn0.xml
│   ├── P.dyn_qN.xml、P.dvscf_qN
│   └── P.phsave/control_ph.xml、patterns.N.xml
├── q2r.in、q2r.out、P.fc.xml
├── matdyn_phband.in、matdyn_phband.out、P.phband.freq
├── matdyn_phdos.in、matdyn_phdos.out、P.phdos.dat
└── P_band.labelinfo.dat、4.qe-phonon-<模式>.jobs
results/4.qe-phonon-<模式>/
└── phonon.png、phonon.plot.json、相应 phband／phdos 数值表
```

`dyn0` 保存网格／q 列表，`dyn_qN` 是动力学矩阵，`dvscf_qN` 是一阶自洽势响应，`patterns.N.xml` 保存与响应一致的扰动基底。`P.fc.xml` 是 q2r 力常数，`P.phband.freq` 是路径频率，`P.phdos.dat` 是 DOS 及投影数据；三者不能替代 EPW 所需的 `save/` 响应交付。

### 执行与续算

```bash
epw_phonon -c "input.toml" --stage phonon -s
epw_phonon -c "input.toml" --stage phonon --resume -s
```

index／coords 恢复只重提失败 q，保留已完成 q；init 失败先恢复 init，collect 失败且 q 已全完成时只恢复 collect。仍等待的 collect 依赖按新作业号更新。q2r／matdyn 失败时，已有有效 PH 响应继续复用。状态损坏、冻结配置不匹配或回执未知时停止，不猜测重建。

已有外部 PH `save/` 的接续使用显式导入，前提是符合入口所要求的已有电子数据；不是重跑 PH：

```bash
epw_phonon -c "input.toml" --import-phonon "external-phonon/save" -s
```

### 绘图方法

```bash
epw_phonon -c "input.toml" --stage phonon --plot
```

从已有频率／DOS 或保存图参重绘声子谱＋总量／元素 DOS。元素曲线需要真实原子投影列，纯重绘不会调用 matdyn 补投影。当前组合图从 0 显示至最高路径频率，虚频判断仍需读取保留的原始负频数据。

## 第 5 步：Wannier 拟合与电子比较

### 输入文件

读取第 2 步均匀网格电子态、`5.epw-wannier` 原生参数、`.wannier90`／`.postw90` 子段、选窗设置和高对称路径。电子比较另读取第 3 步 QE 路径数据；缺少这些参考数据应由其所属阶段处理。此步不需要第 4 步 PH 或第 6 步粗模型。

生成 `epw_wannier.in`；EPW 内嵌 Wannier90 拟合模型。独立 `postw90.x` 仅计算已有模型的 DOS，不执行第二次 Wannier 拟合。

### 代码执行流程

![第 5 步执行流程图](assets/epwflow-nine-steps/step-05.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["选择 wannier，读取 NSCF 电子态与选窗"] --> B{"已有拟合检查点可复用？"}
    B -->|否| C["准备临时电子工作数据，生成 epw_wannier.in"]
    C --> D["EPW 内嵌 Wannier90：拟合并输出原生路径能带"]
    D --> E["核验 wout 收敛、实际窗口、ukk、mmn 与 bvec"]
    B -->|是| E
    E --> F{"模型有效？"}
    F -->|否| X["保留拟合现场，尝试生成明确标注的 diagnostics"]
    F -->|是| G["保留有效模型；释放已不需要的临时电子工作数据"]
    G --> H["读取原生路径坐标／标签与第 3 步 QE 曲线"]
    H --> I{"已有相容 postw90 DOS？"}
    I -->|否| J["由同一 NSCF 补齐 postw90 输入与 eig，运行 postw90"]
    I -->|是| K["复用 DOS 后处理"]
    J --> K
    K --> L["保存比较数值，绘制近费米与全能窗组合图"]
    L --> M["发布 results/5.epw-wannier"]
    J -->|失败| Y["保留有效模型，只恢复失败后处理"]
    L -->|图失败| Z["保留数值与科学结果，显式重绘"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[拟合与电子比较](../../../epwflow/src/foundation/workspace_science.rs)、[Wannier 收敛](../../../epwflow/src/interpolation/wannier.rs)、[电子绘图](../../../epwflow/src/foundation/workspace_plot.rs)、[诊断](../../../epwflow/src/foundation/wannier_diagnostics.rs)。

### 文件存储与含义

```text
5.epw-wannier/
├── epw_wannier.in、epw_wannier.out、wannier.sh
├── P.win、P.wout、P.chk
├── P.ukk、P.mmn、P.bvec
├── P_band.dat、P_band.kpt、P_band.labelinfo.dat
├── P.eig、P.wpout、postw90.out、<postw90 实际 DOS 文件>
├── band.eig、sampling.json、metrics.json、electronic*.json／csv
├── diagnostics/<拟合曲线、spread 历程及 diagnostic.json>
└── 5.epw-wannier.jobs
results/5.epw-wannier/
└── electronic.png、electronic-from-lowest-to-highest.png、相应图参与数值
```

`P.win`／`P.wout` 是模型实际参数与日志，`P.chk` 为 Wannier 检查点；`.ukk` 保存流形／变换信息，`.mmn` 和 `.bvec` 是粗网格接续使用的重叠矩阵与近邻数据。`*_band.kpt`／标签说明原生取点，`.eig` 是 postw90 所需的带能。postw90 DOS 文件名由原生输出解析，不凭扩展名猜测。

当前编号映射把电子比较数据放在第 5 步目录；历史 `comparison-native/electron/` 不是当前必须建立的目录。临时 `out/` 在模型核验后可释放，不把它当作完成后永久保存的另一份 NSCF。

### 执行与续算

```bash
epw_wannier -c "input.toml" --stage wannier -s
epw_wannier -c "input.toml" --stage wannier --resume -s
```

一次阶段分配执行拟合、科学核验和必要电子后处理；重复正常请求复用相容结果。postw90 失败保留拟合结果，恢复只补必要后处理；拟合自身失败则恢复相应科学任务，不把未收敛诊断图当成成功模型。

### 绘图方法

```bash
epw_wannier -c "input.toml" --stage wannier --plot
```

已有组合图参时按当前电子显示能窗原位重绘；没有完整比较数据时可生成已有拟合诊断。QE 实线先绘、EPW 蓝色虚线后绘，保留各自原生取点和共同费米零点，不补算或重采样强制重合。该命令不调用 postw90 补缺失 DOS。

## 第 6 步：粗网格模型与声子比较

### 输入文件

粗模型直接消费第 2 步电子态、第 4 步 `save/`、第 5 步 `P.ukk`／`.mmn`／`.bvec`，以及 `6.epw-coarse` 原生参数；生成 `epw_coarse.in`。EPW 复用既有 Wannier 变换，不重新拟合。

声子比较使用第 4 步实际 `P.phband.freq`／`P.phdos.dat`，以及本步骤模型、路径与比较参数。EPW 色散和 DOS 的采样分别准备；它们不是第 7 步细网格 EPC。

### 代码执行流程

![第 6 步执行流程图](assets/epwflow-nine-steps/step-06.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["coarse_parallel::prepare：核对模型／读者任务状态"] --> B{"粗模型已完成并可复用？"}
    B -->|否| C["交接 NSCF、PH save、ukk／mmn／bvec，生成 epw_coarse.in"]
    C --> D["model 任务：EPW 粗网格 EPC"]
    D --> E["核验原生日志与重启模型，登记科学完成"]
    B -->|是| E
    E --> DC["独立收集四类 decay 并绘制衰减图"]
    E --> PB["phonon-band：只读链接模型，EPW 沿路径求值"]
    E --> PD["phonon-dos：只读链接模型，EPW 在 DOS q 网格求值"]
    PB --> V["核对实际点表、选择记录与原生频率"]
    PD --> V
    V --> F["finalize：核对两个分支，读取第 4 步原生参考"]
    F --> G["导出 EPW 声子表、统计已有共同点，绘制 phonon.png"]
    DC --> R["results/6.epw-coarse：独立保留成功交付"]
    G --> R
    D -->|失败| X["不启动依赖该模型的分支；修复后恢复模型"]
    V -->|失败| Y["保留模型和成功分支，只恢复失败分支"]
    G -->|图失败| Z["保留科学数据，等待显式重绘"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[模型／分支调度](../../../epwflow/src/foundation/coarse_parallel.rs)、[粗网格交接与核验](../../../epwflow/src/interpolation/coarse.rs)、[声子比较](../../../epwflow/src/interpolation/phonon_comparison.rs)、[衰减图](../../../epwflow/src/delivery/decay.rs)。

### 文件存储与含义

```text
6.epw-coarse/
├── epw_coarse.in、epw_coarse.out
├── P.ukk、P.mmn、P.bvec（上游链接）
├── epwdata.fmt、crystal.fmt、vmedata.fmt、dmedata.fmt
├── wigner.fmt、quadrupole.fmt（原生版本实际生成／要求时）
├── out/P.epmatwp
├── decay.H、decay.dynmat、decay.epmate、decay.epmatp
├── phonon-band/epw.in、epw.out、kpoints.dat、qpoints.dat、phband.freq
├── phonon-dos/epw.in、epw.out、kpoints.dat、qpoints.dat、phband.freq
├── <model／phonon-band／phonon-dos／finalize 的阶段脚本与 Slurm 日志>
└── 6.epw-coarse.jobs
results/6.epw-coarse/
├── phonon.png、phonon.plot.json、epw_phband.dat、epw_phdos.dat
└── decay-H、decay-dynmat、decay-epmate、decay-epmatp、decay-overview 等图片与重绘数据
```

`epwdata.fmt` 保存重读所需电子／声子模型和费米信息，`crystal.fmt` 保存结构；`P.epmatwp` 是实空间电子声子耦合模型，通常较大；速度／偶极及 WS 数据按实际原生版本接续。它们不是原始 PW 波函数，不适用密度／波函数免预检条款。

两个声子分支的 `phband.freq` 文件名相同，但前者采样路径，后者采样 DOS 网格，应按目录辨认。新流程直接读取第 4 步参考，不为比较另跑 QE q2r／matdyn，也不读取第 5 步电子曲线。

### 执行与续算

```bash
epw_wannier -c "input.toml" --stage coarse -s
epw_wannier -c "input.toml" --stage coarse --resume -s
```

一次公开提交请求可产生模型、两个独立读者和收尾作业，不是一个脚本做完所有事。模型成功后，某个声子分支失败不重算模型或另一成功分支。第 6 步模型重算与第 9 步读取互相保护，活动／未知任务必须先核清。

### 绘图方法

```bash
epw_wannier -c "input.toml" --stage coarse --plot
```

重读已有分支结果／图参，更新声子组合图及衰减图；缺少原生衰减或频率数据会报告路径，不自动重跑模型。声子比较只画总 DOS，元素声子 DOS 在第 4 步。衰减图固定 PNG／SVG／PDF，是人工局域性诊断，没有自动合格阈值。

## 第 7 步：细网格矩阵元与谱

### 输入文件

读取第 6 步粗模型及其配套重启数据、`7.epw-fine` 的 `nkf`／`nqf`、`fsthick`、`degaussw`、谱设置和费米来源，生成实际参数组目录内的 `epw_fine.in`。不从路径能带反推出积分网格，也不重新运行 SCF／PH／Wannier。

### 代码执行流程

![第 7 步执行流程图](assets/epwflow-nine-steps/step-07.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["native_workspace 选择 fine"] --> B["fine::directory：匹配或分配编号参数目录"]
    B --> C{"该组科学任务及数据已完成？"}
    C -->|是| V["collect_native_fine_at：重新读取原生结果"]
    C -->|否| D["restart::stage：链接粗模型与必要配套数据"]
    D --> E["prepare_fine_at：写 epw_fine.in"]
    E --> F["原生任务执行或提交 EPW"]
    F --> W{"异步作业是否已结束？"}
    W -->|否| P["返回等待，保留作业身份"]
    W -->|是| V
    P -. 再次调用同一公开命令 .-> A
    V --> Q{"日志、谱及用于结果解析的数据有效？"}
    Q -->|否| X["报告失败，成功模型保留；修复后显式恢复"]
    Q -->|是| R["登记当前细网格组科学完成"]
    R --> M["显式 --plot 时只读取已有谱，生成 coupling_strength"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[细网格调度](../../../epwflow/src/interpolation/scheduler.rs)、[参数目录／原生细数据](../../../epwflow/src/interpolation/fine.rs)、[重启模型交接](../../../epwflow/src/interpolation/restart.rs)。

### 文件存储与含义

```text
7.epw-fine/
├── G/                                  # 例如 01.k40x40x40-q20x20x20-fsthick0.4eV-degaussw0.1eV
│   ├── epw_fine.in、epw_fine.out、<功能脚本与 Slurm 日志>
│   ├── epwdata.fmt、crystal.fmt、P.ukk、…（粗模型链接）
│   ├── P.a2f、P.lambda_pairs、P.lambda_k_pairs（实际输出时）
│   ├── selecq.fmt、restart.fmt 或 out/P.ephmat/restart_0.fmt
│   └── out/P.ephmat/{egnv,freq,ikmap,npool,ephmat*}
└── 7.epw-fine.jobs
results/7.epw-fine/G/
└── coupling_strength.<请求格式>、plot.log（显式出图后）
```

同组根 `out/` 中还可链接 `P.epmatwp`。`egnv` 保存费米窗口内电子态及网格信息，`freq` 保存声子频率，`ikmap` 保存映射，`npool` 在原生输出时记录 pool 信息，`ephmat*` 是后续各向异性求解使用的矩阵分片。`selecq.fmt` 是原生 q 选择，restart 记录原生进度信息；它们不是用户应手工编辑的断点开关。

单组也使用编号目录；相同电子参数匹配已有组，不同网格／电子窗口／电子展宽分配相应新组。不按每个声子谱展宽再复制一套细矩阵。文件名和目录参数只是索引，实际复用仍须读取原生数据验证。

### 执行与续算

```bash
epw_superconductivity -c "input.toml" --stage fine -s
epw_superconductivity -c "input.toml" --stage fine --resume -s
```

原生任务结束后重复第一条归集和推进；失败修复后用第二条。恢复复用上游粗模型及可用检查点，不承诺 EPW 从任意 q 点原位接着算；原生 restart 是否可用由实际输入和任务路径决定。

### 绘图方法

```bash
epw_superconductivity -c "input.toml" --stage fine --plot
```

遍历已有编号组的 `.a2f` 和可用 λ 分布，生成耦合三联图。缺少谱时不能构图，缺少 λ 分布只留空相应子图。此步不绘能隙或超导 DOS；格式由 `[plot].formats` 控制，自动触发行为不等同第 8 步。

## 第 8 步：超导求解

### 输入文件

读取 `8.epw-superconductivity` 的 iso／aniso 调用表及对应 `workflow`，选择当前细网格参数组。iso 谱路线直接读取选定 `.a2f`；aniso 和配置要求的 iso 矩阵路线读取 `out/P.ephmat/`、`crystal.fmt`、`selecq.fmt` 等。iso 的全带宽矩阵路径还按实际设置读取 `P.dos`。

每个方法生成自己的 `epw.in`。`muc` 为当前标量 μ*，温度取显式 `temps` 列表；iso／aniso 的展宽、谱来源和方法参数分别处理。不同方法不借用对方能隙，不能把第 7 步固定展宽的谱冒充新展宽重算结果。

### 代码执行流程

![第 8 步执行流程图](assets/epwflow-nine-steps/step-08.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["选择 superconductivity，读取所选细网格直接数据"] --> B{"task"}
    B -->|gap| G["points／batch：按 iso／aniso 展开显式温度请求"]
    G --> C{"方法或温度检查点相容且有效？"}
    C -->|是| K["复用成功方法／温度证据"]
    C -->|否| D["准备当前仍需温度的 epw.in，链接谱或细矩阵"]
    D --> E["每方法一个原生多温度 EPW 作业"]
    E --> W{"作业结束？"}
    W -->|否| P["返回等待；当前 -s 无自动核验／绘图收尾任务"]
    P -. 再次公开调用归集 .-> A
    W -->|是| V["batch::collect：按实际 itemp 与温度拆分，核验收敛及能隙"]
    V --> K
    B -->|tc| L["linear::run：仅 iso 的显式原生线性化温度列表"]
    L --> LV["核验原生线性化表与请求温度一致；不自适应搜索"]
    K --> F{"全部所选方法与温度有效？"}
    F -->|否| X["保留成功温度，报告未完成／失败"]
    F -->|是| R["登记阶段科学完成，归集结构化结果"]
    LV --> R
    R --> SP{"本次指定 skip-plot？"}
    SP -->|否| PL["plot::auto_plot：按现有数据绘制五类分析图"]
    SP -->|是| DONE["保留科学交付，本次不绘分析图"]
    PL --> OUT["写各方法 results 与 plot.log；缺图／坏数据独立警告"]
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[任务分派](../../../epwflow/src/superconductivity/scheduler.rs)、[多温度执行与归集](../../../epwflow/src/superconductivity/batch.rs)、[直接来源](../../../epwflow/src/superconductivity/source.rs)、[线性化求解](../../../epwflow/src/superconductivity/linear.rs)、[完成边界](../../../epwflow/src/foundation/native_workspace.rs)。

### 文件存储与含义

```text
8.epw-superconductivity/
├── <网格标识>/<iso或aniso-mu…-Tc…-degaussq…>/
│   ├── epw.in、epw.out、<方法提交脚本与 Slurm 日志>
│   ├── source.a2f（谱路线）、crystal.fmt／selecq.fmt（矩阵路线）
│   ├── out/P.ephmat/<所选第 7 步矩阵与元数据的链接>
│   ├── P.imag_iso_T／P.imag_aniso_T
│   ├── P.imag_aniso_gap0_T、P.pade_iso_T／P.pade_aniso_T、P.qdos_T（按设置输出）
│   └── point-T.out、point-T.json、归集的能隙文件
├── manifest.json 等组件结构化科学结果
└── 8.epw-superconductivity.jobs
results/8.epw-superconductivity/<网格标识>/<方法参数>/
├── coupling_strength.<请求格式>
├── gap_imaginary_real.<请求格式>
├── aniso_gap_vs_T.<请求格式> 或 iso_gap_vs_T.<请求格式>
└── superconducting_dos.<请求格式>、plot.log
```

`imag_*` 是虚频轴能隙，`imag_aniso_gap0_*` 是原生费米面能隙分布，`pade_*` 是实频延拓结果，`qdos_*` 是超导态密度。不是每个方法／开关都有全部文件。`point-T.*` 是归集后的逐温度证据，不表示每个温度单独提交了 Slurm 作业。线性化路线主要证据是 `epw.out` 中的原生温度／本征值表，不能要求它一定生成非线性能隙图。

网格标识及方法目录由 `batch` 构造，当前网格标识使用参数化的 `01.k…-q…-fsthick…-degaussw…` 名称；不要仅靠它的数字前缀猜测第 7 步实际组号。归集还会生成其内部结果目录，用户优先查看根 `run/results/8.epw-superconductivity/` 下的分析图片。

### 执行与续算

```bash
epw_superconductivity -c "input.toml" --stage superconductivity -s
epw_superconductivity -c "input.toml" --stage superconductivity --resume -s
```

首次提交后等待方法作业结束，再重复第一条进行核验和归集；修复失败原因后才用第二条。恢复保留成功方法及已核验温度，只为仍需计算的请求准备批次。提交回执未知时不得重复提交，原生日志中的收敛也不能代替 DFTFlow 的逐温度核验。

当前原生作业结束后没有自动唤醒这次核验和绘图的收尾任务，该缺口及待实施事项见 [0076 记录](../../specs/0076-epw-superconductivity-plot-suite/acceptance.md#2026-11-20-提交后自动绘图缺口与增补边界)。`task="tc"` 当前只执行显式 iso 线性化温度列表，不做自适应搜索，不从图片推导精确 Tc。

### 绘图方法

```bash
epw_superconductivity -c "input.toml" --stage superconductivity --plot
epw_superconductivity --plot-only --config "input.toml"
```

两者都不执行科学程序；后者只读取根级路径／格式和已有原生数据，不要求完整计算状态有效。图片出现不代表科学核验完成。五类图按方法数据分别生成，缺失时跳过相应图／子图并记录 `plot.log`；格式由 `[plot].formats` 控制，默认 SVG。原生 qdos 已声明 `N_S/N_F` 时不重复归一化。

`--skip-plot` 只关闭本次计算／核验调用的自动超导分析图。单独复制 `results/` 的五类图片通常不足以重画它们，需保留原生方法数据及所选谱的有效来源；具体见[绘图指南](epwflow-plotting.md#重绘已有结果)。

## 第 9 步：路径矩阵元与嵌套

当前解析口径、完整配置、真实数值及验证边界见[第 9 步专题](path-coupling.md)。按用户声明的带对／模式绘制原生 `|g_sym|`，核对完整打印表，不根据电子能量反推简并组，不按声子频率过滤曲线。

### 输入文件

本步为可选诊断，源码入口是 `epw_wannier --stage path-coupling`。QE 分支使用第 1 步 SCF 保存树和完成日志；EPW 分支使用第 6 步已完成模型与批次记录、`KPATH.in`。`fermi_source="f2"` 时另读取第 2 步 XML；`coarse` 从粗模型取值，`scf` 从 SCF 取值，`explicit` 要在两个 EPW 调用中分别给出原生 `fermi_energy`（eV）。不隐式补算第 1～8 步。

配置包括 `[stages."9.epw-path-coupling".epw_g]`、`.nesting` 以及可选的 `.qe_g` 平铺原生调用表和 `[workflow."9.epw-path-coupling"]`。最少明确：

- `epw_g.fsthick`、`qe_g.tr2_ph`、`nesting.fsthick/degaussw/nkf` 等所需原生参数。
- `k`：初始电子晶体坐标，省略为 Γ；必须实际存在于 SCF 采样，所选 QE 带也必须在 SCF 实际带空间中。
- `epw_points_per_edge`、`qe_points_per_edge`、`nesting_points_per_edge`：各自路径密度，QE 项仅启用时必填。
- `fermi_source`、`band_pairs = [{qe=[n,m], epw=[n,m]}]`、`mode_pairs = [[qe_mode,epw_mode], ...]`：明确物理对象对应，不按同号自动猜配对。这里的符号必须替换为用户选择的带号／模式号，均从 1 开始。

其中 `.qe_g` 为可选调用段：省略整个表及其字段时，`qe_points_per_edge` 可省略，只计算并绘制 EPW 矩阵元与 nesting，两项成功即可完成第 9 步；保留该段时启用 QE 直接计算与叠图。旧 QE 数据不会删除，也不会在关闭期间混入新图。

完整配置边界见 [0078 契约](../../specs/0078-epw-path-coupling/contracts.md)和[当前配置解析](../../../epwflow/src/path_coupling/request.rs)，示意编号不代表已验证的 MgB₂ 带／模式对应。

### 代码执行流程

下图展示启用 QE 对比的流程；省略 `qe_g` 后跳过该分支及对应核验，矩阵元图只要求 EPW 有效。

![第 9 步执行流程图](assets/epwflow-nine-steps/step-09.svg)

<details>
<summary>查看流程图源码（Mermaid）</summary>

```mermaid
flowchart TD
    A["request::load：解析可选第 9 步与显式物理对象"] --> B["检查活动任务、模型批次、SCF 实际 k 与带空间"]
    B --> C{"各分支已有有效且相容检查点？"}
    C -->|是| R["复用对应分支，保留成功原生数值"]
    C -->|否| EP["epw-g：只读链接第 6 步模型，写固定 k 与独立 q 表"]
    C -->|否| QE["qe-g：独立复制 SCF 数据，写 ph.in 与 QE q 表"]
    C -->|否| NE["epw-nesting：链接粗模型，写独立密 k 网格和路径 q 表"]
    EP --> E["EPW prtgkk：路径矩阵元"]
    QE --> Q["ph.x electron_phonon=prt：直接矩阵元"]
    NE --> N["EPW nest_fn：原生嵌套函数"]
    E --> VE["核验全表、坐标、窗口及所选对象，导出 epw-g 数值"]
    Q --> VQ["核验全表、坐标和对象，导出 qe-g 数值"]
    N --> VN["核验原生嵌套，导出 epw-nesting 数值"]
    VE --> F["afterany finalize：逐分支核验，独立保留成功结果"]
    VQ --> F
    VN --> F
    R --> F
    F --> MP{"QE 与 EPW 矩阵元均有效？"}
    MP -->|是| M["按所选对象原样绘制 matrix-elements"]
    MP -->|否| MX["报告矩阵元不完整，不伪造叠图"]
    F --> NP{"嵌套分支有效？"}
    NP -->|是| NG["独立绘制 nesting，不受矩阵元分支失败影响"]
    NP -->|否| NX["报告嵌套失败，保留其他成功数据"]
    M --> Z["记录科学与各图／格式状态；图失败仅显式重绘重试"]
    NG --> Z
    classDef default fill:#f3f4f6,stroke:#64748b,color:#111827;
```

</details>

代码入口：[输入准备](../../../epwflow/src/path_coupling/inputs.rs)、[三分支调度与恢复](../../../epwflow/src/path_coupling/scheduler.rs)、[原生表解析](../../../epwflow/src/path_coupling/parse.rs)、[数值导出](../../../epwflow/src/path_coupling/collect.rs)、[两类图](../../../epwflow/src/path_coupling/plot.rs)。

### 文件存储与含义

```text
9.epw-path-coupling/
├── epw-g/epw.in、epw.out、kpoints.dat、qpoints.dat、selecq.fmt、模型链接
├── qe-g/ph.in、ph.out、out/<SCF 保存树的独立工作副本>
├── epw-nesting/epw.in、epw.out、qpoints.dat、模型链接
├── <epw-g／qe-g／epw-nesting／finalize 脚本与 Slurm 日志>
└── 9.epw-path-coupling.jobs
results/9.epw-path-coupling/
├── epw-g.{json,csv}
├── qe-g.{json,csv}
├── epw-nesting.{json,csv}
├── matrix-elements.plot.json、matrix-elements.<请求格式>
└── nesting.plot.json、nesting.<请求格式>
```

EPW 分支的模型通过链接只读共享；QE PH 分支使用独立电子副本，避免回写 SCF 来源。嵌套分支使用自身密 k 网格，不保留固定单 k 的 `kpoints.dat` 冒充积分网格。

矩阵元 CSV 保存实际 q 坐标、路径段／距离、带号、自旋、模式和原生 `|g_sym|`；JSON 还保存完整解析表、实际输入、原生参数、请求、模型批次及几何信息。电子能量、声子频率和其他原生列只留在 `.out`，不参与绘图解析；旧版本结果包仍可重绘，多余字段忽略。嵌套 CSV 保存原生数值，不自行归一化或推断额外单位。这些轻量结果不包含大模型或原始波函数。

### 执行与续算

以下命令已由固定安装入口支持。2026-11-21 使用既有完整路径日志完成重新核验、导出和绘图，未新增科学作业。

```bash
epw_wannier -c "input.toml" --stage path-coupling --check
epw_wannier -c "input.toml" --stage path-coupling -s
epw_wannier -c "input.toml" --stage path-coupling --resume -s
```

一次提交请求准备当前启用的独立分支及收尾。失败恢复复用同批次、同请求的有效分支，仅补失败或缺失项；模型批次／对象改变会影响相容性。提交未知时停止，不自动补全或重算上游。第 6 步写模型与本步读模型互相保护。

### 绘图方法

```bash
epw_wannier -c "input.toml" --stage path-coupling --plot
```

从已导出的轻量 JSON 重建两类图，不要求科学程序、结构文件或粗模型在线；配置和该步结果仍需保留在可解析的位置，日志可记录本次绘图状态。优先使用此专用入口，不将通用 `--plot --results` 当作第 9 步已验证的离线接口。

`matrix-elements` 以 QE 实线先绘、EPW 虚线后绘，纵轴为 `|g_sym|`（meV），两侧使用独立原生 q 采样与共同物理路径距离。按用户声明的带对／模式原样绘图，不检查电子能量、简并空间或声子频率；不因此删点、断线或拒绝出图。原生零值照画，曲线只按物理路径分段。`nesting` 保留原生嵌套函数及标签。格式使用 `[plot].formats`，失败格式不清除已成功格式，自动绘图失败后只由显式 `--plot` 重试。

## 遇到中断时如何选择命令

先查询相应程序状态；以下例子选择第 6 步，其他步骤换成所属程序及阶段：

```bash
epw_wannier -c "input.toml" --stage coarse --status --json
```

查询本身不补图，也不启动计算。按问题分开处理：

1. **排队、运行中或提交回执未知**：不重提，先核清 Slurm 和阶段 `.jobs`；未知不等于失败。
2. **原生作业结束、尚未归集**：重复原来的普通 `--stage … -s`，由原生证据核验后推进。第 7／8 步尤其需要区分这一状态。
3. **科学任务失败**：修复原生输入、程序或数据问题后用相同阶段 `--resume -s`；SCF 的强制重算例外见第 1 步。
4. **科学后处理缺失或失败**：使用该后处理所属阶段的正常／恢复流程。例如缺少 postw90 DOS 不能靠纯 `--plot` 生成。
5. **只有图片坏了或绘图失败**：显式 `--plot`，不加 `-s`、`-r` 或 `--resume`。成功科学数据继续保留。

对已有组合图、范围图、衰减图等支持的数据，可指定结果目录重绘或检查：

```bash
epw_superconductivity --plot --results "run/results/5.epw-wannier"
epw_superconductivity --results-check --results "run/results" --json
```

`--results-check` 对无根索引的当前编号结果只检查是否有图片，不保证全部原生数据或图参完整。第 7／8 步分析和第 9 步使用前文专用重绘路径。复制整个计算工作区时须保留实际链接目标，单独移动结果图不等于可续算，也不一定能重绘。

## 维护与验证边界

本文的流程图采用 Mermaid，随正文保留源码，并提供 SVG 以便不支持 Mermaid 的阅读器查看。图对应当前程序任务流，不为排版省略已有模式、分支或等待／失败出口。内部循环与解析细节通过各节源码链接进入，共同入口不在九张阶段图中重复展开。

SVG 渲染使用 `htmlLabels=false` 和 `flowchart.wrappingWidth=300`，中文字体现用 Noto Sans CJK SC；标签输出为 SVG 文本，不依赖 HTML 节点。后续修改流程图源码时同步更新同名 SVG，保持两者内容一致。

本次只核对代码、文档、命令帮助及图表语法／渲染，不运行 QE、PH、EPW 或 Slurm 作业，不据此声称九步真实科学链已验收。后续源码变化须同步对应步骤，尤其是第 9 步部署状态和第 8 步自动收尾行为。

输入参数的完整名称与单位继续以[原生阶段参数说明](native-stage-config.md)及当前解析器为准；绘图样式和物理含义集中维护在[绘图指南](epwflow-plotting.md)。本手册保留每步必要操作，不复制整套配置或历史验收过程。
