# 实施计划：EPW 统一强制开启 use_ws

**Issue**：[0080](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKXQKQ)；**日期**：2026-11-24；**规格**：[spec.md](spec.md)。

## 技术上下文与结构

Rust 2021、serde_json、TOML 及现有原生输入生成器；Linux 本机编译，兼容其他宿主的纯配置逻辑。无新依赖、实体或存储，因此不新增 data-model.md 和 contracts 目录。

在 `epwflow/src/foundation/native_config.rs` 的配置边界统一遍历已有 INPUTEPW 节：缺省填 true，其他值拒绝。普通解析、受控嵌套导入及 set_native 共用同一处理。有效参数包含 use_ws，序列化和阶段参数沿用当前机制。公共 apply 在最终输出 INPUTEPW 时再确保开启，覆盖直接调用；无配置快照的历史超导输入模板同样显式开启。第 9 步参数白名单允许必开的 true，并从已有比较输入接续已开启的参数。

## 质量门与原则

- KISS／DRY／单一职责：一处定义配置约束，复用所有 EPW 输入公共边界，不逐阶段散落默认值。
- YAGNI：不引入关闭开关、模型迁移、额外核验框架或内存自动估算。
- 保留实际输入一致性检查，旧结果不改写；密度／波函数核验边界不变。
- 不改共享依赖、MPI 或 Slurm，不执行科学计算；编译用既有 build-native 自动覆盖固定入口。

## 需求到设计及验证映射

| 来源 | 组件 | 任务与证据 |
| --- | --- | --- |
| FR-001、SC-001、US1 | native_config::apply，既有 EpwConfig／超导／第 9 步生成器 | T002、T003；实际生成输入回归 |
| FR-002、FR-003、SC-002、US2 | INPUTEPW 归一化和 validate_parameter | T002、T003；关闭拒绝、表达往返和子任务回归 |
| FR-004、SC-003 | 文档、build-native、Gitee | T004、T005；构建和远程核验 |

## 阶段与依赖

先核对当前调用与授权，完成规格；再建立统一配置约束和回归；最后同步说明、构建发布、提交推送并核验远程 Spec。详细证据见 [acceptance.md](acceptance.md)。
