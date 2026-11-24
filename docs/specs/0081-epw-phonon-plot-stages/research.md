# 源码依据与取舍

- EPW 6.1 use_wannier.f90:1713 在 eliashberg 等条件下调用 write_phdos；普通内存路径重新计算完整 q 网格频率，并写原生 freq。EPC 费米窗口选择不等于 DOS 采样。
- 原生 phdos 排除 wf<=eps_acoustic，因此为了用户要求的虚频及零值，DFTFlow 应消费同次完整 freq 做 Gaussian 统计，不修改原生算法。
- 第 7 步矩阵交付与超导映射使用不可约 k、完整 q；readin 明确禁止两个 mesh 开关同时开启。mp_mesh_k 默认推荐 true，完整 k 的 false 仍合法；q 约化与当前完整 freq 契约不兼容。
- Mori 讲义第 19～20 页以 40³ k、20³ q 和 mp_mesh_k=true 运行；Lafuente 第 10～11 页用 filqf 输出路径频率。讲义参数不直接搬到当前物理配置。
- 原版 EPW band_plot 只对 filqf 输出 phband.freq；不为第 6 步 DOS 修改原生代码或引入另一套对称性实现，直接取消重复科学分支。
