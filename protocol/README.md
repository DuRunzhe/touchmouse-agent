# 协议测试向量

`vectors/*.bin` 每个文件是一整条 TCP 帧（`len:u16 | type:u8 | payload`），由
`cargo run --bin gen-vectors` 生成。

客户端实现（手机 App）在 CI 中下载本目录，逐条解码后重新编码，必须与原字节完全一致。

```bash
cd agent && cargo run --bin gen-vectors
```
