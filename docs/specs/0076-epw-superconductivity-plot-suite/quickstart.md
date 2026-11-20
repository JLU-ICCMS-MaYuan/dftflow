# 第 8 步自动收尾与重绘

本页对应 2026-11-20 已确认增补，当前代码及固定命令已更新；自动调度通过公开进程回归，现有 MgB₂ 数据已用安装命令重绘。[需求](spec.md)／[方案](plan.md)／[任务](tasks.md)。

## 常用操作

```bash
# gap：一次提交所选方法，计算结束后自动核验及首次绘图。
epw_superconductivity -c "input.toml" --stage superconductivity -s

# 只重绘已有结果，不运行科学计算或提交作业。
epw_superconductivity -c "input.toml" --stage superconductivity --plot

# 保留兼容的只绘图入口。
epw_superconductivity -c "input.toml" --plot-only

# 本轮科学计算和核验照常，收尾不画图；之后可显式 --plot。
epw_superconductivity -c "input.toml" --stage superconductivity --skip-plot -s
```

图片位于 `<work_dir>/results/8.epw-superconductivity/<细网格>/<方法参数>/`，重绘覆盖各自原图。当前每张温度图和 DOS 图仍对应一个方法的一个 μ*。

## 验证顺序

1. 先用公开进程复现：一次 `-s` 后执行实际生成的隔离方法／收尾脚本，禁止第二次人工推进；旧实现必须失败。
2. 完成自动收尾、未知回执／过期批次／重复进入、显式恢复与单方法回归，再跑公开 `--plot`／`--plot-only` 和跨进程跳过后补图。
3. 用真实输出路径写入错误验证失败报因、科学成功保留、普通推进不自动重试与显式重绘恢复。
4. 独立代码审查后 release 构建覆盖固定入口，用已有 MgB₂ 数据重绘并检查 PNG／SVG／PDF 与实际来源不变；不重新计算能隙。

自动调度使用隔离 Slurm／科学 I/O 替身，真实原生数据用于绘图及视觉验证；均不冒充新增科学计算、Tc 或网格收敛验收。


## 本轮仅方法子目录约定

命令不变；目录及图种以本轮 FR-020～024 为准，实施和回测进度见 acceptance.md。

| 方法子目录 | 文件名（按配置导出 SVG／PNG／PDF） |
| --- | --- |
| aniso | coupling_strength、gap_imaginary_real、aniso_gap_vs_T、gap_aniso_k、superconducting_dos |
| iso | coupling_strength、gap_imaginary_real、iso_gap_vs_T、superconducting_dos |

阶段结果根目录不放图片或旧native.plot.json。aniso_gap_vs_T使用蓝色加权横向柱分布；gap_aniso_k标注真实k编号，较宽单面板留出温度／带图例。iso无k映射不生成k图，标量温度图共用配色和字体。耦合、虚／实频、超导DOS保持指定子目录样式。混合gap_temperature和summary停止生成。

分布／k图需要方法目录既有point-<温度>.json解析证据，其中保存真实状态权重及k／带映射；缺失或损坏时明确报告相关图缺失，其他图继续。不通过原始imag行号猜测k，也不启动科学计算补数据。公开--plot不改科学状态。
