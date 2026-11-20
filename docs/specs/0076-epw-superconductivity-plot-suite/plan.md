# Issue #76: EPW 超导计算自动绘图套件

## 需求概述

在 EPW 超导计算完成后，自动绘制对标 Mori Tutorial (Phys. Rev. B 87, 024505) 的五类核心分析图，并按照计算目录层级镜像输出到 `results/8.epw-superconductivity/` 中。

## 参考论文图表分析

根据 `/home/mayuan/code/dftflow/examples/MgB2/Wed.9.Mori.pdf` 和用户提供的截图，需要绘制以下图表：

### 图 1：电声耦合强度（Fig. 6 in Mori）
- **左图**：各向异性电声耦合 λ_{nk,mk+q}(0) 分布
  - 数据来源：`MgB2.lambda_pairs` 文件（列 1:2）
  - X 轴：λ_{nk,mk+q}，Y 轴：ρ(λ_{nk,mk+q})
  
- **中图**：费米面上各向异性电声耦合 λ_{nk}(0)
  - 数据来源：`MgB2.lambda_k_pairs` 文件
  - X 轴：λ_{nk}，Y 轴：ρ(λ_{nk})
  
- **右图**：Eliashberg 谱函数与累计耦合强度
  - 数据来源：`MgB2.a2f` 文件（列 1:2 为 α²F(ω)，列 1:12 为累计 λ）
  - 左 Y 轴：α²F(ω)（黑线），右 Y 轴：λ(ω)（红线），X 轴：ω (meV)

### 图 2：虚频轴超导能隙（Fig. 7 in Mori）
- **左图**：虚频轴能隙 Δ_{nk}(iω)
  - 数据来源：`MgB2.imag_aniso_XXX.XX` 文件（列 1:4）
  - X 轴：iω (meV)，Y 轴：Δ_{nk}(iω) (meV)
  - 显示所有 k 点的黑色散点

- **右图**：实频轴能隙（Padé 近似）
  - 数据来源：`MgB2.pade_aniso_XXX.XX` 文件（列 1:5）
  - X 轴：ω (meV)，Y 轴：Δ_{nk}(ω) (meV)
  - 密集散点，约 70MB 数据量

### 图 3：各向异性费米面能隙随温度演化（Fig. 8 in Mori）
- **单面板**：当前参数目录、当前 μ* 的能隙温度分布
  - 数据来源：跨温度的 `MgB2.imag_aniso_gap0_XXX.XX` 文件
  - X 轴：Temperature (K)，Y 轴：Δ_{nk}(T) (meV)
  - 每个 k 点一条蓝色曲线，显示各向异性

### 图 4：各向同性能隙随温度演化（Fig. 2 in Mori - 铅的例子）
- **单面板**：当前 iso 参数目录的 Δ₀(T) 曲线
  - 数据来源：从虚频轴 `MgB2.imag_iso_XXX.XX` 提取前导能隙
  - X 轴：Temperature (K)，Y 轴：Δ₀ (meV)
  - 蓝色点+虚线连接

### 图 5：超导态密度 N_S(ω)/N_F（Fig. 9 in Mori）
- **单面板**：当前方法、当前 μ* 的超导态密度，优先 10 K，否则标注实际温度
  - 数据来源：`MgB2.qdos_XX` 文件列 2，除以 `epw1.out` 中的费米面 DOS
  - X 轴：ω (meV)，Y 轴：N_S(ω)/N_F
  - 显示双能隙结构

## 数据文件映射

### EPW 5.9 输出文件清单
```
<work_dir>/
├── MgB2.lambda_pairs           # 所有 (k,k+q) 对的 λ 值
├── MgB2.lambda_k_pairs         # 费米面上各 k 点的 λ_k 值
├── MgB2.a2f                    # Eliashberg 谱函数（12 列 smearing）
├── MgB2.imag_aniso_XXX.XX      # 虚频轴各向异性能隙（温度 XXX.XX K）
├── MgB2.imag_aniso_gap0_XXX.XX # 虚频轴前导能隙（用于温度演化）
├── MgB2.pade_aniso_XXX.XX      # 实频轴能隙（Padé 近似，~70MB）
├── MgB2.imag_iso_XXX.XX        # 虚频轴各向同性能隙
├── MgB2.qdos_XX                # 各温度超导态密度
└── epw1.out                    # 费米面 DOS（归一化用）
```

### 目录层级镜像规则
```
8.epw-superconductivity/
├── 01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/
│   ├── aniso-mu0.1-Tc20-40-degaussq0.5meV/
│   │   ├── MgB2.imag_aniso_020.00
│   │   └── ... (EPW 原始输出)
│   └── ...
└── ...

results/8.epw-superconductivity/
├── 01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/
│   ├── aniso-mu0.1-Tc20-40-degaussq0.5meV/
│   │   ├── coupling_strength.svg      # 三联图
│   │   ├── gap_imaginary_real.svg     # 虚频 + 实频
│   │   ├── aniso_gap_vs_T.svg         # 各向异性温度演化
│   │   ├── iso_gap_vs_T.svg           # 各向同性温度演化
│   │   ├── superconducting_dos.svg    # 超导态密度
│   │   └── summary_all.svg                 # 可选：组合图
│   └── ...
└── ...
```

## 技术架构

### 模块分层
```
epwflow/src/superconductivity/
├── plot/
│   ├── mod.rs                  # 公共绘图接口
│   ├── coupling.rs             # 图 1：电声耦合三联图
│   ├── gap_frequency.rs        # 图 2：虚频/实频能隙
│   ├── gap_temperature.rs      # 图 3-4：能隙 - 温度曲线
│   ├── dos.rs                  # 图 5：超导态密度
│   └── summary.rs              # 可选：五图组合版
└── ...

crates/qf-plot/src/
├── superconductivity.rs        # 底层绘图原语（复用 phonon 样式）
└── ...
```

### 数据流水线
```
1. 检测：扫描 manifest.json，识别已完成的 attempt
2. 解析：读取对应 MgB2.* 文件，转换为 Rust 结构体
3. 归并：按温度分组，构建温度序列
4. 绘图：调用 qf-plot，生成五类图表
5. 镜像：保持相对路径，写入 results/ 对应层级
6. 格式：支持 SVG/PNG/PDF（根级 [plot].formats 控制）
```

## 关键设计决策

### 1. 触发时机
- **自动触发**：`epw_superconductivity` CLI 完成 Tc 求解后，检测到 `complete: true` 自动绘图
- **手动触发**：提供 `epw_superconductivity --plot-only` 参数，跳过计算直接绘图
- **增量更新**：检测 results/ 中已有图表的时间戳，仅重绘需要更新的图

### 2. 数据解析策略
- **容错**：缺失的数据文件跳过对应图表，记录警告但不中断
- **验证**：检查列数、温度标签一致性，拒绝明显损坏的文件
- **缓存**：解析后的数据结构序列化到临时 `.plot_cache.json`，避免重复读取大文件

### 3. 绘图样式
- **复用现有风格**：参照 `qf-plot/src/electronic.rs` 的线宽、颜色、字体
- **对标论文**：
  - 虚频能隙：黑色密集散点（无连线）
  - 温度演化：蓝色实线+点标记
  - 实频能隙：灰色半透明散点（数据量大）
  - Eliashberg：黑线（左轴）+ 红线（右轴）

### 4. 性能优化
- **并行绘图**：五类图表独立，使用 rayon 并行生成
- **大文件处理**：实频轴能隙（~70MB）采样后绘制，避免渲染百万点
- **增量输出**：先生成单张图，最后可选组合为 summary

## 实施步骤

### 阶段一：数据解析（2 天）
- [ ] 定义 Rust 结构体表示五类数据
- [ ] 实现 `MgB2.*` 文件解析器（支持多列格式）
- [ ] 编写单元测试（复用 ubuntu/run 的真实文件）

### 阶段二：核心绘图（3 天）
- [ ] 实现图 1：电声耦合三联图（复用 phonon 直方图）
- [ ] 实现图 2：虚频/实频能隙（散点图 + 采样优化）
- [ ] 实现图 3-4：温度演化（折线图 + 多曲线）
- [ ] 实现图 5：超导态密度（归一化处理）

### 阶段三：集成与镜像（1 天）
- [ ] 在 `epw_superconductivity` CLI 集成绘图入口
- [ ] 实现目录层级镜像逻辑
- [ ] 支持 `--plot-only` 和增量更新

### 阶段四：测试与优化（1 天）
- [ ] 在 MgB2 ubuntu 真实数据上验证
- [ ] 性能测试（70MB 文件 + 多温度点）
- [ ] 文档更新（README + native-stage-config.md）

## 风险与约束

### 已知风险
1. **实频轴文件过大**（~70MB）：采样策略可能影响细节
   - 缓解：固定采样密度（如每 100 点取 1 点），保留局部特征
   
2. **温度点缺失或不连续**：用户可能只算了部分温度
   - 缓解：容错设计，缺失温度点在图例中标注

3. **费米面 DOS 提取不稳定**：epw1.out 格式可能因版本变化
   - 缓解：正则匹配 + 多版本兼容，失败时使用默认值 1.0

### 技术约束
- Rust 绘图库限制：复杂图例需要手动布局
- 内存：70MB 文件需要流式解析或 mmap
- 并行 I/O：需要确保 results/ 目录创建的线程安全性

## 验收标准

1. **功能完整性**
   - [ ] 五类图表全部绘制成功
   - [ ] 目录层级与 8.epw-superconductivity 一致
   - [ ] 支持 SVG/PNG/PDF 多格式输出

2. **数据准确性**
   - [ ] 图 1 与 Mori Fig. 6 视觉对照吻合
   - [ ] 温度演化曲线单调性与物理预期一致
   - [ ] 超导态密度归一化正确（N_F 读取准确）

3. **性能要求**
   - [ ] MgB2 ubuntu 全数据（10+ 温度点）绘图 < 30 秒
   - [ ] 70MB 实频文件不触发 OOM

4. **用户体验**
   - [ ] `--plot-only` 无需重算即可重绘
   - [ ] 缺失文件不中断整体流程
   - [ ] 图表文件名清晰、易识别

## 参考资料

- 论文：[Phys. Rev. B 87, 024505 (2013)](https://journals.aps.org/prb/abstract/10.1103/PhysRevB.87.024505)
- Tutorial PDF：`/home/mayuan/code/dftflow/examples/MgB2/Wed.9.Mori.pdf`
- 真实数据：`/home/mayuan/code/dftflow/examples/MgB2/ubuntu/run/8.epw-superconductivity/`
- 现有绘图模块：
  - `crates/qf-plot/src/electronic.rs`（能带对比）
  - `epwflow/src/delivery/native_plot.rs`（声子三类图）

## 后续扩展

### 短期（与本需求无关，不在本 Issue 范围）
- 交互式 HTML 版本（使用 plotly.js）
- 各向异性能隙的 3D 费米面投影

### 长期
- 与 Jupyter Notebook 集成
- 自动生成 LaTeX 论文插图代码

## 2026-11-18 回测说明

实际实现、原生格式补充及待验收边界见 [acceptance.md](acceptance.md) 与 [tasks.md](tasks.md)。本规划中的解析缓存、按时间戳增量出图和可选汇总图尚未实现，不表示当前行为；本轮仅复用已有科学输出重绘，不补算缺失数据。

## 方案 B：完整五类图实施计划（2026-11-19）

### 当前状态诊断

**✅ 已完成**：
- 绘图功能完整实现（36 项专项回归通过）
- 图 1、3、4 的数据已存在（λ 分布、虚频能隙温度演化）

**❌ 待完成**：
- 图 2 实频能隙缺失（需要 Padé 延拓数据）
- 图 5 超导态密度缺失（需要 qdos 数据，可选）
- 109 项测试失败（Issue #51 日志格式变更的遗留问题，与绘图功能无关）

### 补充计算方案

#### 阶段一：数据补充（预计 1 小时）

**步骤**：
1. 修改 `input.toml` 添加 `lpade = true` 和 `npade = 50`（iso 和 aniso 两个部分）
2. 清理旧数据：`rm -rf run/8.epw-superconductivity`
3. 重新提交：`epw_superconductivity --stage superconductivity -c input.toml -s`
4. 等待完成（约 15-30 分钟）
5. 验证数据：检查 `MgB2.pade_aniso_*.00` 文件

#### 阶段二：绘图验证（预计 30 分钟）

**步骤**：
1. 自动绘图或手动触发：`epw_superconductivity --plot-only -c input.toml`
2. 检查五类图文件
3. 视觉对比 Mori PDF（Fig. 6, 7, 8, 2, 9）
4. 数值验证（累计 λ、最大能隙、Tc）

#### 阶段三：测试修复（预计 2-3 小时）

**步骤**：
1. 更新测试夹具 `direct_submit.rs` 为 schema_version=3（合并日志格式）
2. 逐批验证修复
3. 确认 109 项失败降至 0

#### 阶段四：文档与提交（预计 1 小时）

**步骤**：
1. 更新 `acceptance.md` 记录完整五类图验收结果
2. 更新 `README.md` 和 `native-stage-config.md`
3. 更新 `tasks.md` 标记任务完成
4. 提交代码并关闭 Issue #76

### 时间线

**总计**：约 4.5-5.5 小时（1 个工作日内完成）

### 参考文档

- **完整操作手册**：[operation-manual.md](operation-manual.md)
- **Mori PDF**：`examples/MgB2/Wed.9.Mori.pdf` 第 23-27 页
- **EPW 参数说明**：`lpade`、`npade`、`qdos_k` 的详细说明


## 2026-11-19 实施调整

μ* 列表暂缓；保留当前单值科学输入。绘图层直接取消两类温度图和 DOS 图的第二参数占位 Panel，复用 qf-plot 既有按面板数生成尺寸的逻辑，不新增布局配置或科学计算。每张图只对应自己的方法参数目录。

## 2026-11-20 增补执行方案：自动收尾与公开重绘

对应 FR-014～019／SC-014～018。采用 L2 方案对齐；并发、后台作业及固定命令发布按高风险边界独立审查。用户已选 Claude Code 完成两轮只读方案审查，并以“确认，开始”认可本版增补及实施。产品代码先在独立源码与构建缓存中实现及验证，再精确应用任务补丁，保留其他会话改动。

### 外部行为与复用

- 一次 gap `-s` 提交所选方法，然后自动提交依赖其结束的收尾作业；单方法同样支持。收尾复用当前结果收集、科学核验、交付及五类绘图，不增加科学执行链。
- `superconductivity/batch.rs` 负责当前方法及其实际回执；`foundation/native_jobs.rs` 提供原有任务持久化、提交和终态核验；`foundation/native_workspace.rs` 提供科学完成边界。
- 复用 `foundation/coarse_parallel.rs` 已有 `afterany` 收尾模式和 `foundation/slurm.rs` 头部／引号处理；优先直接调用合适的现成公共函数，不为第 8 步另造通用调度框架。
- `foundation/program.rs` 接隐藏收尾入口及当前公开 `--plot`；`superconductivity/plot/mod.rs` 复用 `PlotTask`／`plot_existing`，自动绘图只针对当前已核验方法，显式重绘保留已有数据发现方式。
- 不更改图种、物理参数、μ* 列表、tc 搜索推进、科学数据格式、密度／波函数核验边界，不隐式补算上游。

### 调度、状态和失败恢复

1. 从实际提交回执汇总当前方法作业号，安排唯一 `afterany` 收尾；`afterany` 只唤醒核验，不代表科学成功。父提交进程退出，不占计算分配等待子任务。
2. 复用第 8 步阶段日志与 `.jobs`，不新增状态目录、清单版本或常驻进程。收尾使用本轮冻结配置、批次身份和固定命令路径，写入前拒绝过期回调。
3. 收尾仅收集、核验和交付，不进入准备／重新提交科学方法的分支；活动／未知回执明确报告，不猜测失败或重提。
4. 部分提交保留成功回执。显式恢复只补未完成方法或温度，并为当前任务建立正确收尾依赖；成功方法不重算。旧工作区已结束结果可只补收尾。
5. 复用目录锁和短暂日志写锁；方法不互相等待，不持工作区长锁运行并行分支。
6. `--skip-plot` 显式传到收尾进程，不能仅依赖线程局部变量；跳过不妨碍科学归集／核验，之后 `--plot` 可补图。
7. 首次绘图成功／失败单独记入现有日志。失败报因，保留科学完成；普通重复推进不重试失败绘图。`--plot` 为显式重试入口。
8. `-r` 仍在已有分配中运行，不递归 `sbatch`；旧 tc 完成入口不扩大成无人值守搜索。

### 实施范围与隔离

候选代码范围为 `superconductivity/batch.rs`、`superconductivity/plot/mod.rs`、`foundation/native_jobs.rs`、`native_workspace.rs`、`program.rs` 及确有必要的现有日志访问点；优先不修改其他阶段。独立收尾若需新模块，只在 `superconductivity/finalize.rs` 内，不新增公共调度框架。关联测试为 `tests/support/superconductivity_plot_0076.rs`、`support/multitemperature.rs`、`tests/superconductivity_plot.rs`。

master 当前存在第 9 步等其他任务改动，`program.rs` 也是共享触点。文档草稿按不重叠文件／追加区隔离；实现前重新核对工作区，确定安全隔离方式。禁止提交、暂存或恢复他人改动，不自动创建分支或推送。

本次不迁移数据、不删除目录；代码可通过独立提交撤销，已提交 Slurm 作业不随代码回退自动撤销。活动／未知作业存在时不得覆盖其脚本或正在使用的命令。release 成功后仅覆盖固定入口，不保留第二套公开版本。

### 验证节奏与执行契约

- 先新增公开进程复现：一次 `-s` 后执行实际生成脚本，不再次人工推进；旧实现必须失败。然后修改代码，使同一用例通过。
- 全部代码和测试写完后统一跑关联局部快测；失败修复后重跑同一组，最多三轮，不删除、忽略或弱化测试。
- 快测入口：`bash "scripts/build-native.sh" test --release --package epwflow --test three_stage_execution superconductivity_plot_0076 --locked --jobs 2`；同目标过滤 `multitemperature`；以及 `--test superconductivity_plot`。先确认新增用例编入这些目标。
- 实际执行生成的收尾脚本，验证未知回执、过期批次、重复进入和真实 I/O 写入失败；不能只检查脚本文字或 Mock 返回成功。`--plot` 使用调用即失败的科学／调度替身，证明无隐含计算。
- 独立代码审查后统一执行 `bash "scripts/build-native.sh" build --release --package epwflow --locked --jobs 2`，成功覆盖固定命令；若有并发编译，先隔离源和缓存，避免替换进程测试正在核验的程序。
- 固定入口用已有 MgB₂ 数据 `--plot`，实看 PNG／SVG／PDF，核对实际读取来源及科学状态不变，不重算科学阶段。
- 对新失败先修复；怀疑既有失败时用独立源／缓存对照同名用例，不引用旧的 109 项历史数量代替当前验证。
- 对照原话、FR／SC、契约、任务及证据后勾选任务；代码存在、测试通过、固定入口覆盖、远程发布分别报告。

### 独立只读审查

Claude Code 已完成两轮只读审查；补充核对后认为方案可行、无方案阻断，需补齐入口、快作业时序、部分提交和旧目录细节。主会话已对照源码复核，不直接采纳审查伪代码或未经证实的结论。

已纳入的实施细节：

1. **入口与收集职责**：隐藏入口拟用 `--superconductivity-task finalize`，由共用 `foundation/program.rs` 分派，不在二进制薄入口另造解析器。从 `batch.rs` 终态收集分支提取只收集函数，供普通推进与收尾共同调用。收尾不得直接调用可能准备／重提科学任务的 `batch::run_mode` 或 `native_workspace::advance`。
2. **身份与快作业**：把阶段 `Batch`、所选方法、冻结配置路径、收尾提交身份和实际依赖集存入现有日志；入口携带预期批次及收尾身份，分别完整相等比较，不用不同随机 token 的前缀匹配。身份先于提交落盘；回执尚未回填但收尾快速启动时，按现有 Slurm 分配身份机制核对。收尾自取锁并重新读取记录，不能假定父进程已释放锁；与重复 `-s` 并发时只允许一个写者。
3. **部分提交与旧作业**：仅在全部所选方法有可靠回执或已结束证据时安排正式收尾；部分提交失败则报缺项、保留已提交方法，不为不完整计划提交正式绘图收尾。显式恢复补齐后建立完整依赖。对已结束但待收集的方法直接核验原生证据，不将被 Slurm 清理的旧作业号强塞进新依赖或重算科学任务。
4. **选项与目录**：生成收尾调用时显式追加本次 `--skip-plot`；输出复用现有 `stage_results::root(cfg)` 的 `<work_dir>/results/`，不搬迁历史结果、不新增旧路径递归搜索。自动绘图使用本轮已核验方法目录集合，不全树扫描历史方法；手动入口保留已有发现能力。

未采纳的建议：资源硬编码违背 `[slurm].header` 唯一来源；`--force-resubmit` 违背未知回执禁止重提；新增目录参数及配置指纹清单超出范围；清空 `batches` 不能解释 `attempts=0`；删除现有完成绘图入口会破坏 `-r`／tc 兼容。普通推进与新收尾应共用首次绘图尝试判定，保留完成边界，不重复画图。

影响限于第 8 步 gap 自动调度和重绘入口核验，不变更物理量。代码可独立提交撤回；已提交作业须按实际状态处理，不能靠代码回退撤销，本轮文档阶段不取消作业。发现的边界已对应 T053～T058，运行和发布仍待实际验证。

### 实施时补充的兼容事实

关联多温度回归在独立基线 b1f5923e 为 1 通过、6 失败：旧测试仍直接用只接受平铺目录的 Run::load，且旧归档只保留 iso/aniso 直接子目录，会删掉编号细网格父目录中的旧参数结果。为兑现 FR-015／019 的成功结果保留和恢复，workspace.rs 仅增加编号细网格目录保留条件；测试改用当前编号工作区公开 points::published 重验，并模拟执行新增收尾。原参数值、调用次数、科学有效性及旧结果不变的断言均保留，未跳过或弱化用例。修正后 16 项提交／恢复回归全通过。

Claude Code 对 9 个实际修改文件独立深审返回 PASS，无 Must Fix；主会话复核其关键路径，并以实际测试日志核对通过数量，不采用审查报告中未执行的示例命令作为验证。

主工作区组合回归首次被其他任务新增的粗模型 prtgkk=false 显式输入拦截，失败均发生于第 6 步前置准备。仅在隔离夹具中显式填写相同的 false 值，不修改第 9 步生产逻辑，不降低输入一致性校验；随后主工作区 16 项组合回归全部通过，固定模块命令构建覆盖成功。


### 再次复现后的最小修正

`finalize::submit` 直接复用当前方法任务的已确认回执，submitted／running 的正整数 job ID 加入 afterany；awaiting_validation／validated／failed 沿用已结束结果处理。prepared／submission_pending／unknown 仍拒绝。不新增持久化协议或调度器，不在正常新提交链路额外查询控制器。

`slurm::parse_controller_active` 接受合法非 RUNNING 的 `NumNodes=min-max` 请求范围，返回已分配节点数 0；拒绝反向／损坏范围及 RUNNING 范围。严格启动守卫保持。实现范围限于这两个模块与 0076 回归；复现旧实现两项失败后，同组 18 项回归及 3 项 Slurm 单元通过，独立只读审查 PASS。真实空目录验收结果见 acceptance.md。


## 仅方法子目录出图：执行方案

本轮用户已确认移除根目录图、完成检查脱钩及验证后定向清理，并明确新增样式／k图要求。复用 FR-020～024／SC-019～023，不另建重复 Issue。保留自动 afterany 收尾，不改变科学参数、μ*或 tc 搜索。

1. 在编号第8步的 batch::finish、workspace_science::refresh_post 等生产完成入口移除旧 delivery::finalize_to 绘图依赖，沿用 Run／阶段既有科学核验；非编号交付包保持现状。通用结果重绘不能被残余 native.plot.json 引回根目录旧图。
2. 方法层只读取已有 point-<温度>.json 的解析能隙及真实 k／带／权重，局部验证方法、温度、有效状态和数据维度；不调用全链 verify／科学执行，不新增清单或状态格式。缺映射只报告相关图缺失。
3. 在 qf-plot 共用原语中增加横向分布柱绘制能力，原有三联／双联／DOS绘制保持；aniso_gap_vs_T 使用原根目录图的分箱／权重及柱宽语义。新增方法层 gap_aniso_k，按真实k编号散点，iso无状态映射不伪造k图。
4. 所有改动在 /var/tmp/dftflow-0076-method-plots 独立源码及构建缓存验证；该快照包含0079并发改动作为基线，只回写本任务差异，共享文件逐块合并。禁止发布或提交0079为本次改动。
5. 先新增失败回归，再统一执行 plot 集成、0076自动收尾／多温度／完成状态回归及相关旧交付回归。代码完成后独立只读审查，再统一构建覆盖固定入口，真实既有数据 --plot 对照四张参考，检查27方法图片及科学内容／状态不变。
6. 保存参考后，按5个明确旧文件名和3格式及native.plot.json共16项清理本例根目录。图像可由原始科学数据恢复，不接触科学原始文件、未知文件和方法子目录；新代码可独立提交撤回。新输出通过后才清理，不通过则保留原图并报告。

允许修改：superconductivity/batch.rs、plot模块与必要新小模块、foundation/workspace_science.rs、stage_results.rs、delivery/{mod,native}.rs、qf-plot超导原语、相应测试，以及本Spec、Overview、使用说明。代码禁止无关格式化。Claude只读方案挑刺及最终代码审查按用户此前指定执行，成立意见回写；不推送、不关闭Issue。


### 回测定位的显式结果入口补充

新增回归保留现有 `-c` 配置但删除结构／科学程序后，`--results-check --results` 在到达delivery前被program.rs完整Config::load拦截；同路径的显式重绘也受影响。这违反本轮结果只读和FR-016的无关科学依赖边界，不能通过重命名配置或弱化测试绕过。

将 `foundation/program.rs` 纳入最小实现范围：显式结果目录的plot／results-check在完整科学配置读取／备份前分派到既有EpwCommand处理；沿用原格式、输出、JSON参数及禁止科学执行／恢复、独立结果不与stage混用的限制。内部allocated入口和其他科学路径不变。--collect保留既有显式--work及科学配置约定；测试先带正确--work执行归集，再删除无关科学文件验证检查与重绘。


### 回测定位的公共入口修正

公开--results-check及--plot --results在有-c配置时，旧program::dispatch会先Config::load／备份，从而读取与重绘无关的结构文件；已由缺POSCAR的公开用例实测拒绝。这是FR-016／020／021的既有只读要求未贯穿入口，修正范围增加foundation/program.rs：显式结果路径的检查／重绘先分派到已有结果命令，保留禁止计算／恢复混用和原参数约束，不进入科学配置加载或备份。--collect仍按原契约提供--work及必要配置，不借本次扩大能力。
