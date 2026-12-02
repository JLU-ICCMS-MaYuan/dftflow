# 需求设计与验收文档

本目录保存各项需求的 Spec、计划、技术任务、契约与验收证据。Issue 正文、开闭状态和未完成行动统一在 [Gitee Issues](https://gitee.com/mayuan_JLUPHY/dftflow/issues) 维护，本地不保留 Issue 正文备份或状态表。2026-11-20 起，Gitee 为代码与需求协作主平台，GitHub 保留历史来源。

- 当前已实现行为：[功能总览](../overview/README.md)。
- 大型项目总体规划：[规划目录](../plan/)。
- 各项详细设计与验收：进入本目录相应编号子目录，按其中的 Gitee Issue 链接关联协作记录。

## 编号与历史记录

Issue 标题统一使用“四位数字编号 空格 功能标题”，与对应本地 Spec 目录的数字前缀一致，开放和关闭的 Issue 均须带编号。已有目录保留至少四位数字的历史编号；Gitee 实际 Issue 使用平台分配的字母数字标识，通过对应 Spec 的 Issue URL 关联，不批量重命名历史目录。新增需求按现有最大数字编号递增，先创建带编号标题的 Gitee Issue，Spec 目录沿用该数字编号。历史本地编号 0051 的实空间衰减图已对应 [0054](0054-epw-real-space-decay/spec.md)，历史本地编号 0052 的测试说明调整已对应 [0071](0071-epw-readme-no-tables/spec.md)，不得与现有历史编号 #51、#52 混用。

历史编号 0075 有两项独立需求：[声子 q 点并行提交](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRUX) 对应 `0075-phonon-parallel-qpoints/`；[K_POINTS 数组格式](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVL) 对应 `0075-kpoints-unified-array-format/`。两项分别维护，不按重号合并。

文档随当前代码发布到 Gitee 的 `master` 分支，后续修改统一在本地 `master` 进行并跟踪 Gitee 的 `origin/master`；推送仍需用户明确授权。GitHub 的原 `rust-master` 改名为 `rust-version`，原 Python 版本保留在 `python-version`。2026-10-22 的首次迁移和状态回写说明作为历史记录保留在根目录 `AGENTS.md`；当时的数量、状态和旧目录不作为当前协作状态依据。

- [0081 声子色散与 DOS 按计算阶段交付](0081-epw-phonon-plot-stages/spec.md)：第 6 步色散、第 7 步完整细网格频率 DOS；不修改原生程序。
- [0082 第 4 步电声耦合、Tc 与元素贡献](0082-epw-phonon-epc-tc/spec.md)：逐点 EPC 归集、三个默认 μ* 的原生 Tc 后处理与元素贡献图。

- [0083 声子 q 点可选分组提交](0083-phonon-qpoint-groups/spec.md)：workflow.groups、组内顺序计算、逐 q 恢复及不额外占名额的归集。
