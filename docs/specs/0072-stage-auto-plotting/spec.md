# Feature 规格：各阶段计算完成后自动绘图

> **当前协作入口（2026-11-20）**：[Gitee Issue IKWRU9](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRU9)。协作状态以 Gitee 为准；下文的 GitHub 入口及旧的本地未发布说明保留历史语境。本目录保留历史编号，Gitee 远程设计文件链接待代码发布后核验。

> **协作入口**：[GitHub Issue #72](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/72)。Issue 已在 GitHub 登记，协作状态以 GitHub 为准；本文件保留设计与历史验收。Spec 远程链接待发布及验证。

**Issue**：[GitHub Issue #72](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/72)

**创建日期**：2026-11-17

**状态**：当前范围的功能验收通过；远程发布与 Issue 关闭门待完成

## 原始需求记录

> epw_phonon 正常完成 SCF/NSCF/PH（nosplit/index/coords）后，自动执行。即：比如我执行完成了：epw_phonon -c "input.toml" --stage scf -s，我就需要脚本自动完成scf 的绘图功能，就是那个每条能带的能量范围的图。
> epw_phonon -c "input.toml" --stage nscf -s 执行完也自动绘每条能带的能量范围的图
> epw_phonon -c "input.toml" --stage electronic -s 执行完也自动绘制电子能带和 dos图
> epw_phonon -c "input.toml" --stage phonon -s 执行完也自动绘制声子的相关的图

> 3. Electronic 阶段完成后自动画图
> 遗漏了：电子的 pdos 的图。

> 第 5 步 epw-wannier也是一样的计算完要画图
> 第 6 步 epw-coarse也是一样的，计算完就要画图。

### 后续验收范围确认

> ## 下一步
>
> ### 等待复测验证
>
> 验收报告提供了复现命令：
> ```bash
> DFTFLOW_THREE_STAGE_TEST_ROOT="/home/mayuan/code/dftflow/docs/local/0072-stage-auto-plotting/cases" \
>   bash "scripts/build-native.sh" test -j 2 -p epwflow --locked \
>   --test issue_0072_acceptance issue_0072_ -- --nocapture --test-threads=2
>
> ```
>
> 需要你或验收团队重新运行探针，确认：
>
> 1. ✅ B01 探针通过：`issue_0072_electronic_renderer_failure_keeps_scientific_completion`
> 2. ✅ B04 探针通过：显式结果包重绘探针
> 3. ❌ B02 探针失败预期：删除或修改为不再检查"四类对比图"
> 4. ❌ B03 探针失败预期：删除或修改为只检查当前阶段补图
>
> ### 待办事项
>
> -  复测验收探针
> -  更新 `docs/specs/0008-epwflow-foundation/three-programs.md:61` 删除"第一阶段禁止绘图"
> -  更新 acceptance.md 记录验收证据
> -  构建并覆盖正式入口
> -  MgB₂ 真实六阶段验证
> -  关闭 GitHub Issue #72

## 附件与推断来源

无上传附件；`images: []`，无图片派生材料。

AI 设计取舍：复用已有绘图函数，不修改图像样式；绘图失败不阻断科学数据交付。

## 背景与目标

当前各阶段计算完成后，用户需要手动调用 `--plot` 选项才能生成图表。这增加了操作步骤，且容易遗漏。用户希望每个阶段执行完成后，立即自动生成相应的图表，无需额外命令。

### 需求结论与变更取舍

- 6 个计算阶段（SCF、NSCF、Electronic、Phonon、Wannier、Coarse）各自完成后立即自动绘图
- 绘图在同一作业/分配内执行，不需要新的提交
- 绘图失败不阻断科学数据交付，但需记录失败状态
- 保留 `--plot` 选项用于显式重新绘图

## 用户场景与验收

### US1：SCF/NSCF 阶段自动画能带范围图（P1）

**价值与优先级理由**：立即诊断能带分布，无需等待后续阶段。

**独立验收**：SCF 阶段完成后自动生成 `scf-band-ranges.png`；NSCF 阶段完成后自动生成 `nscf-band-ranges.png`。

1. 假如 SCF 计算完成且数据校验通过，当科学阶段结束，那么自动生成 SCF 能带范围图。
2. 假如 NSCF 计算完成且数据校验通过，当科学阶段结束，那么自动生成 NSCF 能带范围图。
3. 假如绘图失败，那么记录失败原因，不影响科学数据交付标记。

### US2：Electronic 阶段自动画完整电子图（P1）

**价值与优先级理由**：一次性获得电子能带、DOS 和 PDOS 的完整视图。

**独立验收**：Electronic 阶段完成后自动生成能带范围图和包含电子能带、总 DOS、元素 PDOS 的组合图。

1. 假如 Electronic 计算完成，当 qe_eband 和 qe_eledos 都成功，那么自动生成全部电子图表内容。
2. 假如 PDOS 计算失败但能带和 DOS 成功，那么生成能带和 DOS 图，记录 PDOS 失败。
3. 假如绘图失败，那么科学数据仍标记为完成。

### US3：Phonon 阶段自动画声子图（P1）

**价值与优先级理由**：立即查看声子谱和态密度，无需手动执行后处理。

**独立验收**：Phonon 阶段完成后自动生成声子能带图和声子 DOS 图。

1. 假如 Phonon 计算完成，当 q2r 和 matdyn 执行成功，那么自动生成声子能带图和 DOS 图。
2. 假如绘图失败，那么记录失败状态，不影响声子数据清单发布。

### US4：Wannier/Coarse 阶段自动画对比图（P1）

**价值与优先级理由**：立即对比 QE 和 EPW 结果，评估插值质量。

**独立验收**：Wannier/Coarse 阶段完成后自动生成各自的对比图和衰减图。

1. 假如 Wannier 计算完成，当质量检查通过，那么自动生成电子能带对比图和电子 DOS 对比图（组合为 electronic.png）。
2. 假如 Coarse 计算完成，那么生成声子能带对比图和声子 DOS 对比图（组合为 phonon.png），以及实空间衰减图。
3. 假如质量检查失败但数据完整，那么仍生成诊断图，标记质量失败。

### 边界与异常场景

- 绘图失败不阻断科学数据交付
- 缺少绘图依赖数据时，记录缺失项，不强制生成
- 已有结果复用时，检查图片是否存在，缺失则补齐
- `--plot` 选项显式重新绘图，不重新计算

## 功能需求

- **FR-001**：SCF 阶段完成后，立即在同一作业/分配内自动生成 SCF 能带范围图。
- **FR-002**：NSCF 阶段完成后，立即在同一作业/分配内自动生成 NSCF 能带范围图。
- **FR-003**：Electronic 阶段完成后，立即生成：Electronic 能带范围图、电子能带图、电子 DOS 图、电子 PDOS 图。
- **FR-004**：Phonon 阶段完成后，立即生成：声子能带图、声子 DOS 图。
- **FR-005**：Wannier 阶段完成后，立即生成电子能带对比图和电子 DOS 对比图（组合为 electronic.png）。
- **FR-006**：Coarse 阶段完成后，立即生成声子能带对比图和声子 DOS 对比图（组合为 phonon.png），以及实空间衰减图。
- **FR-007**：绘图失败时，记录失败原因到 readable_state，不阻断科学数据交付标记。
- **FR-008**：保留 `--plot` 选项，允许用户显式重新绘图，不重新计算科学数据。
- **FR-009**：已有结果复用时，检查当前阶段的图片文件，缺失则补齐，不调用科学程序。各阶段只负责补齐自己的图片，不跨阶段补齐上游阶段的图片。

## 成功标准

- **SC-001**：SCF/NSCF 阶段执行 `-s` 完成后，对应的能带范围图文件存在且有效；绘图失败时 readable_state 记录失败原因。
- **SC-002**：Electronic 阶段完成后，能带范围图和包含能带、DOS、PDOS 的组合图存在；PDOS 失败时能带范围及能带／总 DOS 图仍生成。
- **SC-003**：Phonon 阶段完成后，声子能带图和 DOS 图存在；绘图失败时声子数据清单仍正常发布。
- **SC-004**：Wannier 阶段完成后，电子对比图存在；Coarse 阶段完成后，声子对比图和实空间衰减图存在。
- **SC-005**：绘图失败时，科学数据交付状态不受影响，用户可通过 `--plot --results <阶段结果目录>` 重新生成图表。
- **SC-006**：已有结果复用时，当前阶段缺失图片自动补齐，不触发 SCF/NSCF/PH/EPW 重新计算。各阶段只负责补齐自己的图片。

## 假设与依赖

- 沿用 0068 的能带范围图绘图函数
- 沿用现有 QE 绘图模块（`workspace_qe_plot`）和交付绘图模块（`delivery/`）
- 绘图函数的图像样式、配色、DPI 等参数保持不变
- 各阶段的科学数据校验逻辑不变

## 待确认决策

无。需求已明确，可直接进入实施计划。

## 范围外事项

- 不修改现有绘图函数的图像样式或配色
- 不增加新的图表类型
- 不改变科学数据校验逻辑
- 保留 `--plot` 结果包接口，并修复对能带范围图报告的识别

## 澄清记录

采用用户后续验收指令：第 5 步交付电子能带／总 DOS 对比，第 6 步交付声子能带／DOS 对比及衰减图；不要求两步各自重复四类图。FR-009／SC-006 只要求当前阶段补图。历史原话保留，上述结论替代先前 AI 推断。

## 最终草案确认

用户已明确要求按 B02／B03 调整后的边界复测、回填、安装及真实验证，满足关闭条件后关闭 #72；不重复请求实施授权。

## 正式落档与确认记录

对应 [GitHub Issue #72](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/72)；父级 [GitHub Issue #8](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/8)。
