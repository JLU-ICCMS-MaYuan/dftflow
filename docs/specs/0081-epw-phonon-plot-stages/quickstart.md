# 快速验证

第 6 步完成模型和路径插值后生成色散对比；第 7 步完成每组细网格后生成声子 DOS 对比。无需额外运行科学程序生成绘图数据。

```bash
epw_wannier -c "input.toml" --stage coarse -s
epw_wannier -c "input.toml" --stage coarse --plot
epw_superconductivity -c "input.toml" --stage fine -s
epw_superconductivity -c "input.toml" --stage fine --plot
```

配置保留各组 nkf/nqf，第 7 步使用 mp_mesh_k=true、mp_mesh_q=false。显式 --plot 覆盖已有组，缺失或损坏的频率须报错，不能自动执行 EPW／matdyn。旧 use_ws=false 模型仍遵守 0080 原有输入一致性约束；本项不转换旧模型。
