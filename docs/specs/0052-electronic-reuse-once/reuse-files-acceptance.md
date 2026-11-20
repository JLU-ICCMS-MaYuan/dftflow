# 按实际文件接续：实施与验收记录

日期：2026-11-17。依据：[修订需求](reuse-files-spec.md)、[八步数据说明](reuse-files-stage-data.md)。用户明确要求“好，按照 0052 的要求开始落地实现代码把”，中断后要求“继续”。本记录只描述本轮实际实现与验证；未操作或关闭线上 Issue。

## 交付内容

- 指定阶段只处理自身及直接文件，不再展开祖先链、递归核验批次或顺带刷新其他阶段图表。第 5、6 步提交分配前检查直接元数据，缺文件报告路径，不先提交再补上游。
- 接续点按实际文件输出编号阶段及 7 空格续行，同次命令去重；本阶段已完成使用 stage_complete，不把状态检查冒充文件复用。
- 编号路径不生成／读取／重建整套 QE、插值科学清单或文件指纹登记；完成日志保存配置与状态，旧登记不再作为科学接续前提。旧非编号内部数据类型保留兼容，不把空清单当成科学成功，原生日志、格式与数值检查仍实际执行。
- NSCF／路径 PW 不取旧 SCF 波函数；PH 取 SCF 电子数据，Wannier／粗网格取均匀 NSCF 数据。赝势来自用户指定目录，原生可写工作副本不链接回用户原件。
- 粗网格读取 ukk／mmn／bvec，不重新拟合，不读取 wout 检查窗口。声子比较不依赖电子曲线，直接使用第 4 步声子参考及第 6 步实空间模型；单位从原生 meV 正确换算为 cm⁻¹，保留原生路径采样。EPW DOS 当前采用 PH 粗 q 网格的四倍网格做插值诊断，不宣称材料网格收敛。
- 细网格不强制读取上游费米能或电子态，用户显式 fermi_energy 与自动绑定不再冲突。目录固定采用编号＋k/q 网格＋fsthick＋degaussw，单组也适用，日志文件不参与编号，新增组保留旧组。
- 第 8 步逐文件软链接所选细矩阵、DOS、晶体和 q 点数据；iso 谱路线没有矩阵也能读取输入。沿用原生 fila2f：空字符串选择矩阵路线，非空谱路径使用短链接。矩阵路线可以按第 8 步 degaussq／nqstep 生成新谱，不运行第 7 步、不修改第 7 步原谱。
- EPW 6.0 同时读取 vmedata.fmt、dmedata.fmt；不再检查或提示其未读取的 wigner.fmt。外部 PH 归集不因已取消的产物登记为空而错误拒绝；第 6 步不依赖第 4 步的导入来源标记。

## 新契约验证

| 验证 | 结果 | 覆盖 |
|---|---|---|
| epwflow 完整库测试 | 82 通过，4 个既有 ignored 未计通过 | 参数、原生解析、配置与显式费米能、日志、绘图等 |
| reuse_0052_ 公开进程回归 | 14 通过，无新增忽略项 | 下表各场景 |
| release 构建与发布 | 成功，直接覆盖固定模块入口 | epw_phonon、epw_wannier、epw_superconductivity、epw_clear |
| 四个已发布命令 --help | 全部退出 0 | 制品启动与公开入口 |

公开回归通过真实 CLI、脚本与文件操作执行，但科学程序及 Slurm 均为隔离替身，合成数值只作协议标签，不能用作 λ／Tc 科学参考。

1. NSCF 缺直接输入时停止，不运行 SCF。
2. SCF→NSCF 输出实际来源，不触发电子参考，SCF 不记录受保护文件指纹表。
3. 细网格仅凭第 6 步文件开展，无第 1～5 步现场；01／02 参数组并存，第一组矩阵不变，过期清单不阻断。
4. 缺粗矩阵停止，不补算 QE／EPW 上游。
5. iso 仅有 α²F、没有细矩阵时可绑定输入。
6. PH 在无 NSCF／电子参考时完成，读取 SCF 数据。
7. aniso 的各矩阵文件及配套元数据为所选组的文件软链接，源矩阵不变。
8. 粗网格只具备必要的电子态／响应／变换文件，无 Wannier wout 或电子图仍可完成及输出声子图。
9. 原生程序失败不标记科学完成。
10. 活动作业重复调用不新增提交。
11. 显式逐项调用第 1～7 步可串联完成，不依赖自动补算或科学清单。
12. 第 6 步提交前缺输入立即停止，sbatch 调用为零。
13. iso 矩阵路线按第 8 步展宽与谱点数生成合成协议谱，第 7 步调用数和原谱不变。
14. iso 线性化矩阵路线带齐 selecq 等软链接，不重新运行细网格。

可复查命令：

```bash
bash "scripts/build-native.sh" test -p epwflow --lib --locked -j 2
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution reuse_0052_ --locked -j 2 -- --nocapture
bash "scripts/build-native.sh" build --release -p epwflow --locked -j 2
```

最终本地日志：`/tmp/0052-complete-lib.log`、`/tmp/0052-linear-final-public.log`、`/tmp/0052-complete-build.log`。日志为临时证据，长期复查以命令及仓库测试为准。

## 旧回归与未完成的收敛工作

一次扩展旧用例筛选得到 25 通过、49 失败、55 过滤；不是全量通过。36 项首先停在缺少直接 SCF／NSCF／模型输入，另有旧复用输出、来源标记和电子总览断言等。外部 PH 导入的空登记错误已定位修复；其旧用例随后仍要求来源标记丢失必须阻断后续任务，与按实际文件接续的目标不同。

这些旧用例尚未逐项迁移、复核；不能一概算作已通过或无关，也不能为了使旧断言通过而恢复自动补算／指纹登记。T109 保留这项技术收敛工作。因此本轮交付新契约实现与已列验证，不宣称全部历史回归收敛，不关闭整体需求。

## 构建来源与边界

构建基于当前工作树，包含已经提交的 0070 布局与预算移除改动，以及本机原有未提交的 qf-plot 线条样式改动。本轮不把后者、qf-io 既有测试、示例配置或其他任务的新 Overview 文档纳入提交，不将制品状态与 Git 提交范围混为一谈。

未新增真实 QE／EPW 计算、MPI 科学作业或真实 Slurm 提交，未改历史计算数据，未推送或切换分支，未创建编译版本目录／旧命令备份。原生科学正确性、材料网格收敛及历史数据兼容仍按各自证据判断，不能以替身回归替代。

## 2026-11-20：EPW 6.1 第 6→7 步重启与第 8 步文件边界

### 缺陷与实现

- 本次按用户授权更新 GitHub #52、Spec、代码、固定安装入口并真实回测，不改变历史验收结论，不关闭整体 Issue。
- 删除编号交接对已有 `wigner.fmt` 的排除，沿用软链接和实际来源提示；WS 内容由 EPW 6.1 原生核验。旧版无 WS 文件的读取器保留兼容，不合成数据或补算上游。
- EPW 6.1 原生成功后又发现旧归集器要求不存在的 `npool`／顶层 `restart.fmt`：现直接读取单 image 的 `<prefix>.ephmat/restart_0.fmt`，保留池数、选择点、完整分片、最终写入字节数、有限值与 k 覆盖检查；旧格式仍验证原 npool。
- 当前第 8 步 `ep_coupling=false`、`elph=false`，不读取粗模型 WS 数据，不新增 wigner 链接。矩阵路线只在 iso 且 fbw=true 时交付实际读取的根目录 DOS；新格式不伪造旧 npool。修正线性化完成核验少一级参数目录的旧遗漏，及两个旧测试中的扁平目录断言。
- 遵循最小修改：复用原生格式记录和既有路径／链接函数，不新增版本探测、指纹、清单、并行资源设置或上游自动计算。

### 修复前后验证

1. 新公开入口 `reuse_0052_fine_preserves_wigner_for_native_restart_checks` 在修复前失败；独立进程 traceback 明确为缺少 wigner.fmt。修复后通过且验证链接来源、reuse 提示及源文件不变。
2. 更新前已安装命令在隔离线性化夹具中复现 `No such file or directory`；实际原生输出已经写入两级目录，旧完成核验漏了一层。修正后该公开用例通过。
3. 最终库测试 111 通过、4 既有忽略；native_interpolation 13 通过、1 既有忽略；native_outputs 12 通过、1 显式真实数据用例默认忽略；0052 公开进程专项 17 通过、无忽略。普通回归合计 153 通过。
4. 新格式有效样本的 image 数为 1、首分片写入计数为 2，避免计数偏移错误被相同数字掩盖；截断分片、池数不符和多 image 记录均拒绝。新格式 aniso 在无 npool／DOS／WS 链接时完成协议求解；iso 全带宽矩阵协议进程从求解目录根实际读取 DOS。上述协议数值不作为科学参考。
5. 显式执行只读真实回归 `epw_61_existing_fine_readback`，1 项通过：作业 147 原生数据的 133 个不可约 k 点、216 个 q 点、12 个分片和谱读取均通过；没有改写科学数据或运行科学程序。
6. 独立只读源码审查及补充 DOS 路径复核通过，确认新旧头偏移、完整性检查、单 image 边界及第 8 步读取条件。

可复查命令：

```bash
bash "scripts/build-native.sh" test --release -p epwflow --lib --test native_interpolation --test native_outputs --locked -j 2
bash "scripts/build-native.sh" test --release -p epwflow --test three_stage_execution reuse_0052_ --locked -j 2
EPWFLOW_REAL_FINE_CONFIG="/home/mayuan/code/dftflow/examples/MgB2/ubuntu/input.toml" bash "scripts/build-native.sh" test --release -p epwflow --test native_outputs epw_61_existing_fine_readback --locked -j 2 -- --ignored --exact --nocapture
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked -j 2
```

### 真实第 7 步回测与复用

- 原失败作业 146；第一次修复回测作业 147 原生正常结束，耗时 4.73 秒，归集暴露上述格式差异。147 的原始输出与细矩阵已在本地保留，新归集器只读回测通过。
- 最终通过公开命令 `bin/epwflow/epw_superconductivity -c examples/MgB2/ubuntu/input.toml --stage fine --resume -s` 恢复；作业 148 正常结束，原生 WALL 3.63 秒，退出码 0。作业结束后再次同样调用完成归集，输出 `Stage complete; scientific result validation passed`。
- `run/epw-state/7.epw-fine.log` 的 Scientific status／Status 均为 completed；仅第 7 步重算，第 1～6 步科学程序没有重算。固定 12 MPI、-nk 12、OMP／MKL 单线程；原生输入与失败作业逐字一致，细网格保持 12³/6³。
- 保存的 28 份上游科学日志和粗模型文件校验值全部不变；未对电荷密度和原始波函数做任何核验。原生谱 500 点，积分耦合为 0.5162605，谱文件的 Summed el-ph coupling 为 0.5162397；不是材料网格收敛或真实第 8 步／Tc 验收。
- 四个固定 EPW 入口已 release 覆盖，分别与本次 Cargo 制品逐字比较一致，--help 均退出 0；不保留旧命令或编译版本目录。构建包含当时工作树原有 phonon_comparison 的 prtgkk=false 修改，该修改不纳入本次提交。构建后其他任务又修改了 epw_config、phonon_comparison、coarse_parallel 测试及共享 fixture 的 q 选择段；这些后续改动不属于本次制品的验证范围，也不纳入本次提交。共享 fixture 仅暂存本任务第 7 步相关块。

### 额外绘图检查与未完成项

显式运行 `--stage fine --plot` 失败：当前独立绘图解析器拒绝 MgB2.a2f 第 508 行 `DOS (eV)`，报 `unexpected a2f footer`。原生谱／矩阵归集器已正常读取同一数据；科学阶段仍为 completed。本轮记录这项已有绘图兼容缺口，不重试绘图、不重算科学、不放宽科学核验，也不宣称图片交付完成。该待处理项写回 GitHub #52，原有 T109 历史回归迁移及 Spec 远程链接门仍保留。

当前行为已同步 Overview 和八步文件说明；根 README 的安装和命令使用方式没有变化，无需修改。不推送、不切换分支、不运行真实第 8 步。原始日志、两次作业证据和校验记录位于本地忽略目录 `docs/local/2026-11-20-0052-wigner/`。

## 2026-11-20：第 7 步多版本主谱绘图回测

### 来源与修改

用户明确要求“这是不是因为不同的 epw 版本导致的问题，我希望在第 7 步绘图这里，可以兼容多个 epw 版本的情况。”，本次授权覆盖 T116 的修复与绘图重试。

本地 external/q-e 的 qe-7.4.1 在 epw.f90 声明 EPW 5.9，qe-7.5 声明 6.0；两者 supercond.f90::evaluate_a2f_lambda 尾注无 DOS。当前 6.1 在相同主谱尾部写 DOS (eV)。三者列序都为 ω、N 组 α²F、N 组累计 λ。版本因素已证实，但实现按文件实际内容适配，不探测或运行外部 EPW 版本。

- parse_a2f 支持有／无 DOS 的已知尾注，DOS 值须是单个有限非负数。未知尾注和损坏数据仍拒绝，没有泛化成跳过所有文字。
- 含原生展宽计数时校验正 N、列数溢出、表头位置／重复和 1+2N 列数；取第一展宽 α²F 对应的累计 λ。旧无计数表头和无表头数据保留第 12／不足时末列契约。
- 源数据和科学程序不变；不积分、重采样或伪造 λ。不把 spectral.f90 缺逐点累计 λ 的带后缀文件扩展为本次支持格式。共享第 8 步绘图读取器同时获得此兼容修复，不新增求解功能。

### 修复前后回归

新增三项解析回归在修复前全部失败：当前 DOS 尾注拒绝、双展宽 λ 错列、损坏计数表头未拒绝。修复后 release 库测试 114 通过、4 既有忽略；superconductivity_plot 集成测试 16 通过；公开 CLI `stage_plot_cli::plot_cli_fine_and_superconductivity_use_only_existing_stage_data` 1 项通过，共 131 项通过。

覆盖 EPW 5.9／6.0 无 DOS、6.1 可选 DOS、Fortran D 指数、单／双展宽、旧契约，以及计数错误／零／溢出、重复／中途表头、列数不匹配、NaN／Inf／负 DOS／缺值／多值、未知尾注、坏数值、频率乱序和累计 λ 下降。公开入口同时重绘旧／新参数组，科学程序、后处理与 sbatch 调用均为零。独立只读方案审查和实现复核通过。

```bash
bash "scripts/build-native.sh" test --release -p epwflow --lib --test superconductivity_plot --locked -j 2
bash "scripts/build-native.sh" test --release -p epwflow --test three_stage_execution stage_plot_cli::plot_cli_fine_and_superconductivity_use_only_existing_stage_data --locked -j 2 -- --exact
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked -j 2
bin/epwflow/epw_superconductivity -c "examples/MgB2/ubuntu/input.toml" --stage fine --plot
```

### 构建与真实图像

- 四个固定 EPW 命令 release 覆盖成功，安装制品与 Cargo 输出逐字一致、--help 均退出 0。不建立版本目录或旧命令备份；构建包含当时共享工作树其他任务的既有第 6 步改动，该部分不纳入本次提交或第 7 步验收结论。
- 使用现有作业 148 的 EPW 6.1 原生文件重绘，命令退出 0，输出 fine_grid_plots: 3、plot_warnings: 0。没有运行科学程序或提交作业。
- 图片位于 `examples/MgB2/ubuntu/run/results/7.epw-fine/01.k12x12x12-q6x6x6-fsthick0.4eV-degaussw0.1eV/coupling_strength.{png,svg,pdf}`。PNG 实看为完整三联图，1800×600；SVG XML 解析通过、1800×600；PDF 为 1 页、1800×600 pts。两个 λ 分布和 α²F／累计 λ 曲线都有实际数据，plot.log 记录三份真实来源及三种格式输出。
- 重绘前后 43 份科学文件及阶段日志校验值一致。原有第 7 步 completed 状态和 λ 结果保持不变，不核验电荷密度或原始波函数。
- 旧版本只核对对应源码及格式回归，未执行 EPW 5.9／6.0 科学程序。本次确认 6.1 真实重绘通过，不宣称任意未知分支或未来版本格式都受支持。

原始日志与科学文件校验记录位于忽略目录 `docs/local/2026-11-20-0052-a2f-compat/`。T116 的上轮失败记录保留，本节为用户明确授权后的新结果；T116／T117／T118 已完成，T109 历史回归收敛和 Spec 远程发布／链接门仍未完成。Overview 及 0076 主谱契约已回写，根 README 使用方式不变。GitHub #52 保持开放；不推送、不重开 #76。
