# Linux 支持

桌面 Agent 已支持 Linux，两种注入后端按会话自动选择：

| 会话 | 后端 | 说明 |
|---|---|---|
| X11 / XWayland | XTest（`libX11` + `libXtst`，运行时 `dlopen`） | 无需编译期依赖，能拿到屏幕分辨率 |
| Wayland / 无头 | `uinput` 虚拟设备 | 创建"虚拟鼠标 + 虚拟键盘"两个设备，libinput 视为真实设备；拿不到分辨率 |

键盘走同一套 HID usage 映射：X11 用 `XKeysymToKeycode` + `XTestFakeKeyEvent`，
uinput 用 `EV_KEY`。`Text` 消息会按字符映射成按键（含 Shift），当前按 **US QWERTY** 布局处理。

选择逻辑：`XDG_SESSION_TYPE` / `WAYLAND_DISPLAY` / `DISPLAY`。X11 优先，失败回退 uinput。

## 构建

```bash
cd agent
cargo build --release        # 产物：target/release/tm-agent
```

`uv`/依赖均不需要：X11 走 `dlopen`，没装 `libXtst` 也能编译；Wayland 只依赖内核 `uinput`。

## Wayland：给 `/dev/uinput` 权限

```bash
echo 'KERNEL=="uinput", GROUP="input", MODE="0660", OPTIONS+="static_node=uinput"' \
  | sudo tee /etc/udev/rules.d/60-touchmouse-uinput.rules
sudo udevadm control --reload && sudo udevadm trigger
sudo modprobe uinput
sudo usermod -aG input "$USER"      # 重新登录生效
```

验证设备能创建：

```bash
sudo libinput debug-events --show-keycodes   # 启动 Agent 后应出现 "TouchMouse Virtual Pointer"
```

## 运行

```bash
./target/release/tm-agent                 # 局域网 + 自动生成配对码
./target/release/tm-agent --local         # 只监听本机
./target/release/tm-agent --token 123456
```

启动后终端会打印二维码与配对码，手机同一 Wi-Fi 下即可发现。

### systemd 用户服务（可选）

`~/.config/systemd/user/touchmouse.service`：

```ini
[Unit]
Description=TouchMouse Agent
After=graphical-session.target

[Service]
ExecStart=%h/touch-mouse/agent/target/release/tm-agent --no-qr
Restart=on-failure
Environment=DISPLAY=:0
Environment=XAUTHORITY=%h/.Xauthority

[Install]
WantedBy=default.target
```

```bash
systemctl --user daemon-reload
systemctl --user enable --now touchmouse
```

## 托盘

`linux/tm-tray.py`，功能与 macOS 菜单栏对齐，**自动适配两种托盘协议**：

| 桌面 | 协议 | 说明 |
|---|---|---|
| GNOME（AppIndicator 扩展）/ KDE / Ubuntu / 新版 XFCE | StatusNotifierItem（AyatanaAppIndicator3） | 会话总线上有 `org.kde.StatusNotifierWatcher` 时自动使用 |
| XFCE / MATE / Cinnamon（老版本） | XEmbed `GtkStatusIcon` | 没有 SNI 宿主时自动回退 |

菜单项：

- 状态行：`等待连接` / `已连接 · 设备名` / `Agent 未运行`；Wayland 缺少 uinput 写权限时显示
  `需要 uinput 权限`，或 `等待连接 · 键盘/手势受限` / `已连接 · 设备名 · 键盘/手势受限`
- **显示配对二维码**（受限时变为 **查看授权引导**）：打开同一个弹窗；正常显示二维码、`IP:端口`、
  配对码、连接状态（等价于 macOS 弹出面板），受限时切换为授权引导
- 打开配对面板 / 复制配对码 / 重启 Agent / 退出

### 授权引导（Wayland）

托盘每秒检测一次会话类型与 `/dev/uinput` 是否可写，决定弹窗内容：

| 会话 | `/dev/uinput` 可写 | 弹窗 |
|---|---|---|
| X11（`DISPLAY`） | 不参与判定 | 显示二维码与配对码（XTest 注入，无需授权） |
| Wayland（`XDG_SESSION_TYPE=wayland` 或设置了 `WAYLAND_DISPLAY`） | 是 | 显示二维码与配对码（uinput 注入） |
| Wayland | 否 | 只显示引导：原因、操作步骤、udev 命令与「复制命令」按钮；**不显示二维码/配对码** |
| 未知（两者都没有） | 不参与判定 | 不显示引导，交由状态行提示 Agent 是否运行 |

- `/dev/uinput` 用 `os.open("/dev/uinput", os.O_WRONLY)` 实际打开判断，不用 `os.access`
  （组权限/euid 下不可靠），也不会创建设备。
- 授权后下一次轮询（约 1 秒）自动从引导切回配对信息，无需重启托盘。
- 引导中的命令与上文「Wayland：给 `/dev/uinput` 权限」一节相同；「复制命令」会原样复制
  完整的多行命令。
- 弹窗底部的能力表：Wayland 且 `/dev/uinput` 不可写时，指针 / 点击 / 滚动、键盘输入
  与系统手势全部标为 **受限**（uinput 是唯一注入后端）；X11 下均可用。
- 弹窗底部同时显示注入后端：优先读 `~/.touchmouse/status.json` 的 `permissions.platform`
  （`x11` → XTest，`wayland` → uinput），Agent 未运行或字段缺失时按本地会话判断。

依赖：`python3-gi` + `gir1.2-gtk-3.0`（桌面发行版通常已装）；
要启用 SNI 需再装 `gir1.2-ayatanaappindicator3-0.1`，缺了会自动回退 XEmbed。

```bash
# 手动启动（调试用）
python3 linux/tm-tray.py --show-qr
```

安装脚本会把它加入 autostart，登录桌面后自动出现。

## 本地面板

Linux 没有原生托盘（AppIndicator/SNI 需要真实桌面环境才能验证），Agent 内置一个只监听回环的配对面板：

```
http://127.0.0.1:47655
```

显示连接状态（含设备名/地址/连接时长）、配对二维码、配对码、电脑名，每秒自动刷新。
Wayland 且 `/dev/uinput` 不可写时，面板改为授权引导（原因 + 步骤 + udev 命令 + 复制按钮），
不显示二维码卡片；权限就绪后自动切回。macOS 上强制开面板时同理按「辅助功能」状态切换。
命令行开关：

```bash
tm-agent --panel              # 强制开启（macOS 默认关闭）
tm-agent --no-panel           # 关闭
tm-agent --panel-port 47700   # 换端口
```

应用菜单里会有 **TouchMouse** 图标，点击直接打开面板（`.desktop` 见 `linux/`）。

## 一键安装

```bash
scripts/install-linux.sh
```

安装二进制到 `~/.local/bin`、注册 systemd 用户服务、添加桌面入口。

## 防火墙

```bash
sudo ufw allow 47653/tcp
sudo ufw allow 47654/udp
```

## 一键验证

```bash
scripts/verify-linux.sh
```

会依次执行：检查会话类型与 `/dev/uinput` 权限 → 构建 → 单测 → 起 Agent → 用模拟客户端发一段
指针轨迹/点击/滚动 → 打印 Agent 日志。

## 已知限制

- 托盘使用 XEmbed（`GtkStatusIcon`），GNOME/KDE 的 StatusNotifierItem 版本待补。
- 键盘按 US QWERTY 布局映射，非美式布局的字符可能需要改用 `Text` 直发。
- Wayland 下 `Welcome.screen_w/h` 返回 `0x0`（协议里仅作参考，指针走相对位移）。
- 多显示器：X11 用相对移动无需处理；uinput 由合成器负责指针加速与边界。
- 需要处于图形会话中（`DISPLAY` 或 `WAYLAND_DISPLAY` 存在）；纯 SSH 无头环境只能创建 uinput 设备，指针不会出现在任何屏幕。

## 冒烟测试

```bash
# 终端 A：启动 agent
./target/release/tm-agent --local --token 123456

# 终端 B：发送一段指针轨迹 + 点击
./target/release/tm-sim --token 123456 --seconds 3

# 终端 C：观察注入事件（需要 input 组权限）
sudo libinput debug-events
# 或
sudo evtest /dev/input/eventX
```

## 排障：服务版"能连上但敲键盘没反应"

systemd 用户服务的环境里没有 `HOME`，Xlib 因此找不到 `~/.Xauthority`，XTest 注入会
静默失败（日志里仍显示使用 X11）。服务单元必须显式设置：

```ini
Environment=DISPLAY=:0
Environment=XAUTHORITY=%h/.Xauthority
```

临时验证：`systemctl --user show-environment` 里应有 DISPLAY；或手动
`DISPLAY=:0 XAUTHORITY=$HOME/.Xauthority ./tm-agent` 对比。
