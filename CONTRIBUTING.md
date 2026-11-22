# 贡献指南

- 运行 `cd agent && cargo test` 与 `cargo build --release` 后再提交。
- 协议改动必须同步更新 `docs/protocol.md` 与 `protocol/vectors/`，并保持向后兼容。
- 新增依赖请说明理由；Agent 核心目前只依赖 `qrcode`。
- 提交信息使用英文，说明动机与影响。
