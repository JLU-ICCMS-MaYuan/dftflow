# 技术研究与取舍

1. 当前 INPUTEPW 白名单无 use_ws，原生输入模板也未显式设置；需要实际修改输入生成边界，而非仅改示例。
2. 第 5～7 步通过 EpwConfig 最终调用 native_config::apply；超导 attempt::render 也调用 apply；第 9 步从 phonon_comparison::branch_input 继承输入。因此配置归一化加公共输出保证可覆盖全链。
3. 显式 false 拒绝而非静默覆盖，符合“一定要开启”，且便于定位旧输入中的冲突。错误保持英文。
4. 配置导出、阶段科学参数使用归一化后的 true；不依赖来源表达。不额外建立参数清单。
5. coarse::collect 和 phonon_comparison::validate 已核对实际输入；保留该边界，旧关闭模型需要显式重算。本轮不改写计算目录、不提交新作业。
6. 用户的 SiP₂ 结果是动机；完整高对称路径／DOS、加权电声尾部仍需另行科学验证。此 Feature 验收的是参数必开和程序交付。
