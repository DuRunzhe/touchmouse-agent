//! 用 `protocol/vectors/*.bin` 做编解码一致性检查。

use std::fs;
use std::io::Cursor;

use tm_agent::protocol::{read_frame, ClientMsg};

#[test]
fn protocol_vectors_roundtrip() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../protocol/vectors");
    let mut checked = 0;
    for entry in fs::read_dir(&dir).expect("vectors 目录缺失") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("bin") {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let mut cursor = Cursor::new(bytes);
        let (typ, payload) = read_frame(&mut cursor).unwrap().expect("空向量");
        let msg = ClientMsg::decode(typ, &payload).expect("解码失败");
        let (typ2, payload2) = msg.encode();
        assert_eq!((typ, payload), (typ2, payload2), "向量 {} 重编码不一致", path.display());
        checked += 1;
    }
    assert!(checked >= 8, "向量太少: {checked}");
}
