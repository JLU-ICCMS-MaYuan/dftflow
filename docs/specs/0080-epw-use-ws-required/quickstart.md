# 快速验证

旧 input.toml 可以继续省略 use_ws。八阶段配置如需显式表达：

```toml
[stages."6.epw-coarse"]
use_ws = true
```

以上仅为字段片段，其他必填参数沿用现有配置。第 9 步在各自 epw_g／nesting 子段填写；不放到 baseparams，不改 Wannier90 的 use_ws_distance。

```bash
bash scripts/build-native.sh test --release --locked -p epwflow --test use_ws
bash scripts/build-native.sh build --release --locked -p epwflow --bins
```

生成输入必须出现唯一 `use_ws = .true.`。显式 false 或字符串会报错。旧粗模型不会因为新版默认值而转换；实际输入不一致时按既有阶段命令显式重算，不手改历史日志。

模型可能明显变大，提交真实科学任务前按材料、粗网格和实际模型大小配置内存及 I/O；程序不自动改写 `[slurm].header`。
