# 技术任务：第 4 步 EPC、Tc 与元素贡献

## 基础准备

- [x] T001 核对 QE 制品能力、电子输入和 `a2Fsave` 的现行来源；在 `epwflow/src/qe_data/` 复用前序电子数据和既有任务机制，并记录相容性。（FR-001、FR-002、FR-009）

## US1：新算与归集

- [x] T002 [US1] 在 `epwflow/src/qe_data/phonon.rs` 及输入构造接入默认 EPC，隔离 PH 与派生后处理的身份；覆盖三种模式。（FR-001、SC-001）
- [x] T003 [US1] 在 `epwflow/src/qe_data/collect_ph.rs` 和 `phonon_parallel.rs` 接入逐点数据复制、全局 q 后缀映射、失败保留与归集完成后清理，增加 coords 局部重号和删除源目录的回归。（FR-003、FR-004、SC-001、SC-002）

## US2：续算缺点

- [x] T004 [US2] 在 `epwflow/src/qe_data/phonon.rs` 接入 `trans=.false.` 补算与正式 `save/` 恢复，复用已完成 EPC 和声子，同时捕获 EPC 同一次对角化的可核验振动权重。（FR-002、FR-007、SC-002）

## US3：原生 Tc 和元素图

- [x] T005 [US3] 在 `epwflow/src/foundation/native_config.rs` 与第 4 步收尾配置 μ* 列表、参数组目录和原生标准输入执行，校验运行输出并标明错误原因。（FR-005、FR-006、FR-009、SC-003、SC-005）
- [x] T006 [US3] 复用 `epwflow/src/foundation/workspace_qe_plot.rs` 及现有结果交付，逐档验证元素 λ 对总 λ 的加和，实现 Tc 与元素贡献图和只读重绘。（FR-007、FR-008、SC-004）

## 收尾

- [x] T007 按 [MgB₂ 验收路径](quickstart.md) 跑真实第 4 步、回归及固定命令核验；更新 `docs/overview/epwflow/` 和对应使用说明后检查关闭条件。（FR-009、SC-001～SC-005）

依赖顺序为 T001 → T002 → T003，T004 复用 T001 和 T003 的正式数据契约。T005 消费 T003 的归集结果，T006 消费原生输出与同源投影，T007 覆盖全部路径。

## 完成依据

T001～T007 的实现、三模式真实 MgB₂、缺点／历史 save 恢复、μ* 增量、归集故障与基底拒绝、元素加和和只读重绘均见 [验收记录](acceptance.md)。宿主要求的六条定向复测为 62 通过、0 失败、2 项既有忽略；原全量仍有 106 项基线既有失败，不作全绿声明。固定入口构建／哈希／帮助及显式 λ 路径补验记录在同一文档。远程同步、Issue 关闭和最终 Git 提交由宿主按仓库约定完成，不在委托中提前执行。
