# TouchMouse 线协议 v0.1

所有多字节整数均为**小端序**。端口默认 `47653`。

## 1. 传输

| 通道 | 协议 | 用途 |
|---|---|---|
| 控制面 | TCP :47653 | 握手、按键、滚动、键盘、文本、心跳 |
| 数据面 | UDP :47653 | 指针移动（不可靠、低延迟） |

### TCP 帧格式

```
+--------+--------+--------+-------- ... --------+
| len:u16| type:u8| payload[len-1]              |
+--------+--------+--------+-------- ... --------+
```

- `len` = 1（type）+ payload 长度，最大 65535。
- 客户端每 3 s 发 `Ping`，服务端回 `Pong`；服务端 10 s 未收到任何帧则断开。

### UDP 数据报

```
+--------+----------+--------+--------+--------+
| 0x01   | session  | seq    | x:i32  | y:i32  |
| u8     | u32      | u32    |        |        |
+--------+----------+--------+--------+--------+
```

共 17 字节。`seq` 单调递增，服务端只接受 `seq` 更大的包（防重放/乱序）。
`x, y` 是**累计坐标**（int32，单位：设备像素当量），不是增量——见 §4。

## 2. 握手

```
C → S  Hello
S → C  Welcome | Error
```

### Hello (0x10)

| 字段 | 类型 | 说明 |
|---|---|---|
| proto | u16 | 协议版本，当前 1 |
| device_id | [u8;16] | 客户端设备 ID（UUID） |
| name | str | 设备名，如 "Alice 的 iPhone" |
| token | str | 配对令牌，服务端未配置 token 时为空 |

### Welcome (0x90)

| 字段 | 类型 | 说明 |
|---|---|---|
| session | u32 | 本次会话 ID，UDP 包必须携带 |
| screen_w | u32 | 主屏宽度（点） |
| screen_h | u32 | 主屏高度（点） |
| flags | u32 | 能力位：bit0 键盘按键、bit1 文本输入、bit2 系统手势、bit3 捏合缩放、bit4 边缘手势（仅 macOS）、bit5 增强手势（见 §2.1） |

#### 2.1 能力位与授权（bit5）

`flags` 表示**当前可用**的能力，不只是后端实现了什么。macOS 上：

| 位 | 含义 | 置位条件 |
|---|---|---|
| bit0 | 键盘按键 | 后端实现 |
| bit1 | 文本输入 | 后端实现 |
| bit2 | 系统手势（Mission Control、通知中心） | 后端实现（`open -a` / `open -b`，只需辅助功能） |
| bit3 | 捏合缩放 | 后端实现（`CGEvent` ⌘+ / ⌘-，只需辅助功能） |
| bit4 | 边缘手势（右边缘内滑） | macOS 后端 |
| bit5 | 增强手势（App Exposé / 切换桌面 / Launchpad / 显示桌面） | macOS「自动化」已授权 |

未取得「自动化」时 Agent 会清掉 bit5：客户端仍可用三指上滑（Mission Control），
但不应发送 kind 2/3/4/5/6。Linux 上增强手势是直接按键，键盘设备可用时 bit5 置位。
能力位只在握手时下发；授权状态变化后客户端重连即可刷新。详见 `docs/onboarding.md`。

### Error (0x91)

| 字段 | 类型 | 说明 |
|---|---|---|
| code | u8 | 1=版本不兼容 2=token 错误 3=协议错误 4=已有会话被接管 |
| msg | str | 可读描述 |

## 3. 消息

| type | 名称 | payload |
|---|---|---|
| 0x10 | Hello | 见上 |
| 0x20 | Button | button:u8 (0=左 1=右 2=中) · pressed:u8 |
| 0x21 | Scroll | dx:i16 · dy:i16 · phase:u8 |
| 0x22 | Key | usage:u16 (HID Usage ID, page 0x07) · pressed:u8 · mods:u8 |
| 0x23 | Text | utf8 字节串（长度由帧头给出） |
| 0x24 | Gesture | kind:u8（见下表） |
| 0x25 | Zoom | delta:i16（>0 放大） |
| 0x30 | Ping | t:u64（单调毫秒时间戳） |
| 0x90 | Welcome | 见上 |
| 0x91 | Error | 见上 |
| 0x92 | Pong | t:u64（原样回传） |

**Gesture kind**：1 Mission Control、2 App Exposé、3 左切桌面、4 右切桌面、5 Launchpad、6 显示桌面、
7 通知中心（仅 macOS，客户端从右边缘双指内滑触发）。
kind 描述的是**目标**（3 = 去左边的桌面），客户端按 macOS 自然手势方向映射：
三指左滑 → kind 4，三指右滑 → kind 3。

桌面端映射（可在实现里调整）：macOS `⌃↑ / ⌃↓ / ⌃← / ⌃→ / F4 / F11`
（kind 2-6 经 System Events，需要「自动化」授权；kind 1、7 只需辅助功能）；
Linux GNOME/XFCE `Super / Ctrl+Alt+D / Ctrl+Alt+←→ / Super+A / Super+D`；
kind 7 在 macOS 上通过 Accessibility 点击菜单栏时钟（`AXPress`），等价于系统打开/关闭
通知中心；`open -b com.apple.notificationcenterui` 在 macOS 26 上只激活进程、不显示面板，
仅作找不到时钟菜单时的兜底。

**Zoom**：`delta` 为滚轮档数，桌面端按住缩放修饰键（macOS ⌘、其他 Ctrl）滚动。

**Scroll 方向**：`dy > 0` = 向下滚动（内容上移），`dx > 0` = 向左滚动（内容右移）。
客户端按 macOS 默认的「自然滚动」发送：两指上移 → `dy > 0`，两指左移 → `dx < 0`。

**Scroll phase**：0=none，1=begin，2=change，3=end，4=momentum。
**mods 位域**：bit0 Ctrl，bit1 Shift，bit2 Alt/Option，bit3 Meta/Cmd。
**str 编码**：`u16 len` + UTF-8 字节。

## 4. 指针状态机（核心）

客户端维护累计坐标 `(acc_x, acc_y)`，初始 `(0,0)`，每帧把**手指位移**加到累计值上并发送绝对值：

```dart
accX += dx * sensitivity;
accY += dy * sensitivity;
sendUdp(session, seq++, accX, accY);
```

服务端维护已应用坐标 `(app_x, app_y)`，收到包后：

```rust
let dx = x - app_x;
let dy = y - app_y;
if dx != 0 || dy != 0 { injector.move_by(dx, dy); }
app_x = x; app_y = y;
```

**性质**：
- 丢包不丢动作：下一包的累计值天然覆盖丢失的位移。
- 重复包无副作用：`dx = dy = 0`。
- 乱序包被 `seq` 过滤。

会话结束时服务端把 `app` 重置为 `(0,0)`，客户端重连后 `acc` 也归零。

## 5. 坐标系

- 单位是**桌面逻辑点（point）**，与屏幕分辨率无关。
- 原点在左上角，y 轴向下（macOS `CGEvent` 与 Windows 一致）。
- 服务端负责把越界坐标 clamp 到主屏范围内。
- 客户端负责灵敏度与加速曲线，服务端 1:1 执行。

## 6. 版本与兼容

- `Hello.proto` 与 `Welcome` 必须匹配，否则返回 `Error(1)`。
- 新增消息类型时旧端忽略未知 type（v0.1 暂未启用该行为，未知 type 直接断开）。

## 7. 局域网发现（UDP 47654）

客户端向 `255.255.255.255:47654`（以及 `127.0.0.1:47654`，方便模拟器）广播探测包：

```
请求: ASCII "TM?1"   (4 字节)
响应: ASCII "TM!1" | port:u16 | proto:u16 | flags:u8 | name:str
```

- `flags` bit0 = 1 表示需要配对码（当前恒为 1）。
- `name` 为 UTF-8，`str = u16 len + bytes`，与 TCP 一致。
- 客户端连发 3 次（间隔 60 ms），收集 1.5 s，按 `(ip, port)` 去重。
- 无需 mDNS/Bonjour，跨平台且零依赖；跨网段场景用二维码兜底。

### 7.1 TCP 探测兜底

部分网络（实测 iOS 26 + 特定路由器）会丢弃入站 UDP 回包：Agent 能收到 `TM?1`、
也回了包，但手机 App 收不到。此时改用 TCP 探测：

- 客户端连 `host:47653`（控制端口），发送裸字节 `TM?1`
- Agent 识别出该前缀后，直接回与 UDP 完全相同的 `TM!1 | port | proto | flags | name`
  载荷并关闭连接
- 客户端按 `/24` 并发扫描（64 并发、220ms 超时），不依赖广播

正常网络仍优先走 UDP；TCP 只在 UDP 无结果时启用。

## 8. 配对 URI（二维码内容）

```
touchmouse://pair?h=<ip>&p=<port>&t=<token>&n=<name>&v=1
```

- `n` 为百分号编码的 UTF-8 设备名。
- App 扫码后直接建立连接，无需手输 IP 与配对码。
- 二维码由桌面端在启动时打印到终端；token 持久化在 `~/.touchmouse/token`，多次启动不变。

## 9. 重连语义

- 断开后客户端以指数退避重连（0.3s → 5s 封顶），回到前台立即重连。
- 每次重连都是新 `session`，服务端把已应用坐标重置为 `(0,0)`；**客户端必须同时把累计坐标归零**，否则首帧会跳变。
