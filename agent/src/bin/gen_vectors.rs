//! 生成协议测试向量：`protocol/vectors/*.bin`（每个文件是一整帧）。
//!
//! 客户端仓库在 CI 中下载这些向量，用各自的实现解码后必须与之一致。

use std::fs;
use std::path::PathBuf;

use tm_agent::protocol::{write_frame, ClientMsg, PROTO_VERSION};

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../protocol/vectors");
    fs::create_dir_all(&dir).unwrap();

    let messages: Vec<(&str, ClientMsg)> = vec![
        (
            "hello",
            ClientMsg::Hello {
                proto: PROTO_VERSION,
                device_id: [0x11; 16],
                name: "TouchMouse iPhone".into(),
                token: "123456".into(),
            },
        ),
        ("button_right_down", ClientMsg::Button { button: 1, pressed: true }),
        ("button_left_up", ClientMsg::Button { button: 0, pressed: false }),
        ("scroll", ClientMsg::Scroll { dx: -3, dy: 12, phase: 2 }),
        ("key_shift_a", ClientMsg::Key { usage: 0x04, pressed: true, modifiers: 0b0010 }),
        ("text_hello", ClientMsg::Text("hello".into())),
        ("ping", ClientMsg::Ping(42)),
        ("gesture_mission_control", ClientMsg::Gesture { kind: 1 }),
        ("gesture_notification", ClientMsg::Gesture { kind: 7 }),
        ("zoom_in", ClientMsg::Zoom { delta: 2 }),
        ("zoom_out", ClientMsg::Zoom { delta: -2 }),
    ];

    for (name, msg) in messages {
        let (typ, payload) = msg.encode();
        let mut frame = Vec::new();
        write_frame(&mut frame, typ, &payload).unwrap();
        fs::write(dir.join(format!("{name}.bin")), &frame).unwrap();
        println!("{name}: type=0x{typ:02x} {}B", frame.len());
    }
}
