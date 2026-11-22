# 授权与能力引导

原则：**授权是前置动作，能力按授权状态分级展示**。未取得最低权限前，不展示二维码/配对码。

## macOS 菜单栏 App：三态

| 状态 | 判定 | 面板 |
|---|---|---|
| A. 未授权辅助功能 | `AXIsProcessTrusted() == false` | 只显示引导卡（原因 + 三步图文 + 「打开系统设置」）；**隐藏配对信息**；每秒轮询，授权后自动进入 B |
| B. 已授权辅助功能、未授权自动化 | 辅助功能 true，Automation 探测失败 | 正常显示二维码/配对码 + 能力表；自动化项置灰，附「开启增强手势」按钮（跳 自动化 设置） |
| C. 全部授权 | 两者均 true | 主界面，能力全部点亮 |

- 实现：`menubar/Sources/TouchMouse.swift`（`OnboardingState` + `MenuView`）。
  辅助功能由 App 自身每秒 `AXIsProcessTrusted()` 轮询；自动化状态来自 Agent 写入的
  `status.json`（见下），变化后最迟 1 秒刷新。
- 三种状态下菜单栏图标：A 为 `exclamationmark.triangle`，B/C 为鼠标图标（连接时实心）。
- 「开启增强手势」打开 `x-apple.systempreferences:com.apple.preference.security?Privacy_Automation`。

能力表按授权分组：

| 能力 | 辅助功能 | 自动化 |
|---|---|---|
| 指针 / 点击 / 右键 / 滚动 / 缩放 / 键盘 | 必需 | — |
| Mission Control、通知中心（`open -a` / `open -b`） | 必需 | — |
| App Exposé、切换桌面、显示桌面（System Events） | 必需 | 必需 |

> 缩放使用 `CGEvent` 合成 ⌘+ / ⌘-，不经过 System Events，因此只依赖辅助功能。

自动化探测：对 System Events 发一次轻量 Apple Event（`count of processes`），
捕获 `-1743`（`errAEEventNotPermitted`）视为未授权。探测由 Agent 后台线程执行：

- 只在辅助功能已授权后探测（避免在状态 A 提前弹自动化授权框）；
- 未授权时每 3 秒重试一次，已授权时每 30 秒复查一次（撤销后也能及时反映）；
- `--dry-run` 不探测，避免 CI/无头环境弹窗；
- 打包 App 需要 `com.apple.security.automation.apple-events` 权限
  （`menubar/TouchMouse.entitlements`）与 `NSAppleEventsUsageDescription`。

## Linux 托盘

- X11：无需授权，直接显示二维码与配对码。
- Wayland：检测 `/dev/uinput` 可写；不可写时显示引导（udev 命令 + 复制按钮），
  并标注键盘/手势受限；不显示配对信息。
- 实现：`linux/tm-tray.py`。托盘每秒用 `os.open("/dev/uinput", O_WRONLY)` 实际探测，
  授权后自动从引导切回配对窗口；「复制配对码」在受限时禁用。

## 命令行（tm-agent）

同一条原则也适用于 CLI：macOS 未授权「辅助功能」时只打印授权摘要与引导，
**不打印二维码/配对码**；授权后重新运行（菜单栏 App 会自动继续，无需重跑）。
`--dry-run` 不注入，仍会打印配对信息便于联调。

## 手机端

按 `Welcome.flags` 能力位隐藏不可用入口（bit0-5），引导文案与桌面端一致。

| 位 | 含义 | 何时置位 |
|---|---|---|
| bit0 | 键盘按键 | 后端支持键盘 |
| bit1 | 文本输入 | 后端支持键盘 |
| bit2 | 系统手势（Mission Control、通知中心） | 后端支持手势 |
| bit3 | 捏合缩放 | 后端支持缩放 |
| bit4 | 边缘手势（右边缘内滑，仅 macOS） | macOS 后端 |
| bit5 | **增强手势**（App Exposé / 切换桌面 / Launchpad / 显示桌面） | macOS 自动化已授权；Linux 键盘可用 |

- 三指上滑（Mission Control）只要求 bit2；三指下/左/右与四指收拢/张开额外要求 bit5。
- macOS 未授权「辅助功能」时，Agent 不声明任何能力位（`flags = 0`），
  客户端据此隐藏键盘/手势入口（状态 A 本身也不展示配对信息）。
- bit2 开、bit5 关时，触控板页显示「电脑端未开启『自动化』权限」提示条，
  底部手势提示同步收敛为可用项。
- 实现：手机端 App（独立仓库）的 `protocol.dart`、`session.dart`、`touchpad.dart`、`main.dart`。

## 状态文件与面板

Agent 把授权快照写进 `~/.touchmouse/status.json`（原子 rename），菜单栏 / 托盘 / 本地面板共用：

```json
{
  "ip": "192.168.1.5",
  "port": 47653,
  "token": "123456",
  "name": "Mac",
  "pid": 1234,
  "client": null,
  "permissions": {
    "platform": "macos",
    "accessibility": true,
    "automation": false,
    "uinput": null,
    "system_gestures": false
  }
}
```

- `platform`：`macos` / `x11` / `wayland` / `other`。
- `accessibility`、`automation`：macOS 专有，其他平台为 `null`。
- `uinput`：Linux 专有（`/dev/uinput` 可写）。
- `system_gestures`：由上面几项推导出的「增强手势当前是否可用」。
- 本地面板（`http://127.0.0.1:47655`）同样按此展示：未授权时隐藏二维码卡片，
  改为原因 + 步骤 + 命令（Linux）或跳系统设置（macOS），并展示能力表。

## 待办

- [x] SwiftUI 三态引导 + 轮询 + 能力表
- [x] Automation 探测
- [x] Linux 托盘 uinput 检测与引导
- [x] 手机端能力位文案对齐

## 验证

- `cd agent && cargo test`（权限位 / 裁剪逻辑单测）
- 手机端：在手机端 App 仓库执行 `flutter analyze && flutter test`
- `scripts/build-menubar.sh`（SwiftUI 编译 + 签名）
- Linux：`python3 -m py_compile linux/tm-tray.py`，并在 Wayland 实机确认引导 ↔ 配对切换
