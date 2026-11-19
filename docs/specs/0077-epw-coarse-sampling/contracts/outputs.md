# 输出与配置契约

- `phonon-band`、`phonon-dos` 的目录归属由 #70 统一记录。每个子任务各有 `epw.in/out`、`kpoints.dat`、`qpoints.dat`、`selecq.fmt` 及自己的临时 `out/`；模型只以相对链接读取。
- `epw_phband.dat`：注释头说明坐标、距离和单位；每行是段编号、累计倒空间距离、q1/q2/q3 及 3Nat 个频率（cm⁻¹）。断开的路径段不能直接连线。
- `epw_phdos.dat`：注释头包含网格及 Gaussian 定义；两列分别为 cm⁻¹ 和 states/(cm⁻¹)/原胞。只使用 DOS 分支的均匀网格频率，各点等权；虚频保留负号。
- `workflow.6.epw-coarse.dos_qmesh` 为三个正整数，默认沿用原粗 q 网格的四倍，本机示例为 12³；`points_per_edge` 仅控制路径分支。
- `prtgkk` 原生日志保留单位及退化态平均定义，不能冒称复 EPC 张量或完整布里渊区耦合；本期不新增 EPC 图和数据包。
- 科学程序输出英文，`docs/` 说明简体中文；Slurm 资源仍完全来自用户 header。
