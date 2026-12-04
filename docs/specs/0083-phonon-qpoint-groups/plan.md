# 实施方案

1. 沿用 Config 的 workflow 配置视图读取 groups；科学身份排除这个调度字段。
2. `phonon_state.rs` 保留旧 schema=1；分组 schema=2 保存组成员、尝试作业号、逐 q 状态及串行复用点。
3. 新 `phonon_groups.rs` 负责分组调度；现有 `phonon_parallel.rs` 在 groups 非空时分流，旧路径不变。复用 run_init/run_q、原生响应验证、native_jobs、归集与后处理。
4. 初始化验证后先准备全部 q 输入，初始分配成为 group-1，提交其余组。每个 q 使用独立 generation，避免后续失败污染已完成点。
5. 每组结束时在同一短锁事务中更新状态并尝试领取 collect；归集在锁外执行，失败可单独提交 collect 作业恢复。
6. 串行迁移仅在明确 --resume、原作业终态和同物理配置下进行，验证原始 dyn0/control、原生成功回执与 response。为成功旧 q 建立工作区内别名，保留源目录。

重要检查：科学成功与作业退出分离；初始化与第一组合法共享作业号；收尾与任一完成组合法共享作业号；旧模式仍禁止重复作业号；未知回执禁止补提。
