# 快速验证

使用用户自己的结构、赝势和原生程序路径。配置 `workflow.6.epw-coarse.points_per_edge` 和 `dos_qmesh`；本机每个科学任务 12 MPI，线程 1，header 保留 `ulimit -s unlimited`。

```bash
epw_wannier -c "input.toml" --stage coarse --check
epw_wannier -c "input.toml" --stage coarse -s
epw_wannier -c "input.toml" --stage coarse --status
epw_wannier -c "input.toml" --stage coarse --resume -s
epw_wannier -c "input.toml" --stage coarse --plot
```

检查粗模型作业成功后两个子任务均被提交、无相互依赖；本机资源不足时排队是正常调度。核对独立频率／DOS 文件及 QE 叠图、衰减图；重绘不能再次调用原生科学程序。不要将脚本生成、Mock 或提交回执当成科学验收。
