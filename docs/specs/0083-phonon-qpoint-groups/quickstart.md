# 使用与验证

```toml
[workflow."4.qe-phonon-index"]
groups = 4
```

保留已有 workflow 其他字段。coords 使用对应阶段名。删除 groups 仅适用于新未分组批次，不允许在活动或冻结分组批次中静默改变。

```bash
epw_phonon -c input.toml --stage phonon --check
epw_phonon -c input.toml --stage phonon -s
epw_phonon -c input.toml --stage phonon --status
epw_phonon -c input.toml --stage phonon --resume -s
```

开发局部回归：`bash scripts/build-native.sh test -p epwflow --test three_stage_execution phonon_groups --locked -j 4 -- --test-threads=1`。缺省回归：相同目标过滤 `phonon_parallel`，同样限制测试线程。真实运行命令与结果以 acceptance.md 为准。
