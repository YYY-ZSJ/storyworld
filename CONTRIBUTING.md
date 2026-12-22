# 参与 Storyworld

## 报告剧情校验问题

请用虚构的人名和地点写出能重现问题的最短 `.world` 或带 `世界` 围栏的 Markdown。注明运行端、版本、操作、期望结果、实际结果和第一个断点。涉及人物知识时，说明读到第几节、用谁的视角。请勿附上未公开的书稿、含稿网页、私有资料或完整对话。

## 修改后验证

在仓库根目录安装稳定版 Rust、系统链接器和 Node.js 24，然后运行以下命令。

```text
rustup target add wasm32-unknown-unknown
rustup component add rustfmt clippy
cargo fmt --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo clippy --offline --locked --lib --target wasm32-unknown-unknown -- -D warnings
node 构建.mjs
node --test tests/离线.test.mjs tests/回归.test.mjs
```

- 规则放在 Rust 核心。网页与命令行共享同一份结果。修复时先加入能重现问题的测试，检查正常稿、错误稿和相关视角。
- 只动界面时可用 `node 打包.mjs` 重建通用页。断网打开，试删、还原、导入旧稿、导出报告。核对叙事视角与写作台。
- 个人作品保留在 `个人书稿/`。提交前用 `git diff --cached --stat` 检查范围。公开页面只嵌入仓库中的五部示例。打包个人作品时请使用单独的输出文件。
- 在拉取请求中简述修复前后的行为、验证命令、对旧稿的影响。新增规则时同步更新指令说明。
