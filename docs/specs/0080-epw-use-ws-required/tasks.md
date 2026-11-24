# 实施任务：EPW 统一强制开启 use_ws

输入：[规格](spec.md)、[计划](plan.md)、[研究](research.md)。

- [x] T001 核对 AGENTS、Overview、配置生成入口和 Gitee 查重，建立 0080 Issue 与规格。
- [x] T002 [US1、US2] 在 `epwflow/src/foundation/native_config.rs` 统一默认与强制约束，覆盖导入和原生编辑。
- [x] T003 [US1、US2] 在 `epwflow/tests/use_ws.rs` 及既有 interpolation、superconductivity、coarse_parallel_0077、path_coupling_0078 回归中核验实际输入、配置表达、子任务、错误和往返，并运行相关回归。
- [x] T004 更新 `README.md`、`docs/overview/epwflow/native-stage-config.md` 及 `epw_experience.md` 的当前约束与历史边界。
- [ ] T005 执行固定入口编译发布与启动核验，记录 `acceptance.md`，提交并推送 Gitee master，核验远程双向链接。

依赖顺序：T001 → T002 → T003 → T004 → T005。同文件串行执行。

| 需求 | 任务 |
| --- | --- |
| FR-001、SC-001 | T002、T003 |
| FR-002、FR-003、SC-002 | T002、T003 |
| FR-004、SC-003 | T004、T005 |

## 收敛检查

实现后对照原文逐项核对参数覆盖、显式关闭、实际生成输入与固定安装；结果记入验收记录，不把科学建议计为已执行。

T005 的远程发布及双向链接最终证据记录在 Gitee Issue；本地文件随同一次提交发布，不用本地任务勾选代替远程响应核验。
