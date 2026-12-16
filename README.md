# TouchMouse Agent

**中文** | [English](README.en.md)

TouchMouse 的**桌面端**：把 iPhone / iPad 变成电脑的触控板和鼠标，通过 Wi-Fi 局域网连接。本仓库包含 Rust Agent（macOS / Linux 输入注入）、macOS 菜单栏 App、Linux 托盘、线协议规范与测试向量。

> 手机端 App（Flutter）是独立仓库，不在本仓库中；它通过局域网发现或配对二维码与本 Agent 连接。协议与流程见 [docs/protocol.md](docs/protocol.md)。

## 平台支持

| 平台 | 桌面端形态 | 注入方式 | 状态 |
|---|---|---|---|
| macOS（Apple Silicon / Intel） | 菜单栏 App（内置 Agent） | `CGEvent` | ✅ 已验证 |
| Linux X11 | 托盘 + 面板 + 命令行 | `XTest`（鼠标/键盘） | ✅ 已实机验证 |
| Linux Wayland | 托盘 + 面板 + 命令行 | `uinput` 虚拟鼠标/键盘 | ✅ 已实机验证 |
| Windows | — | `SendInput` | ⬜ 计划中 |

## 仓库结构

```
agent/        Rust 桌面 Agent：tm-agent（服务端）、tm-sim（模拟客户端）、gen_vectors
menubar/      macOS 菜单栏 App（SwiftUI，内置 Agent 二进制）
linux/        Linux 托盘（tm-tray.py）与 .desktop 文件
protocol/     线协议说明与字节级测试向量（vectors/）
docs/         架构、协议、Linux 支持、授权与能力引导
scripts/      构建 / 安装 / 验证脚本
.github/      CI：macOS / Linux / Windows 上运行 cargo test 与 release 构建
```

## 安装

### 一键安装（macOS / Linux）

```bash
curl -fsSL https://raw.githubusercontent.com/DuRunzhe/touchmouse-agent/main/scripts/install.sh | sh
```

可选 `VERSION=0.0.1` 固定版本、`PREFIX=/usr/local/bin` 改安装目录。
macOS（Apple Silicon 与 Intel）会同时安装公证过的 `TouchMouse.app` 与命令行二进制；
Linux 会安装 `tm-agent`、`tm-sim`、托盘脚本与桌面入口。

### Homebrew（macOS / Linux）

本仓库同时是 Homebrew tap，公式与 Cask 在 `Formula/`、`Casks/` 下：

```bash
brew tap DuRunzhe/touchmouse-agent https://github.com/DuRunzhe/touchmouse-agent
brew trust DuRunzhe/touchmouse-agent

brew install DuRunzhe/touchmouse-agent/touchmouse-agent   # 命令行 Agent
brew install --cask DuRunzhe/touchmouse-agent/touchmouse  # macOS 菜单栏 App
```

> Homebrew 7 起第三方 tap 需先 `brew trust`；Linux 公式只安装二进制与托盘脚本，
> macOS Cask 同时支持 arm64 与 x86_64（两者都是 Developer ID 签名并公证的 App）。

### GitHub Release

每个 `v*` 标签由 `.github/workflows/release.yml` 自动构建并发布：

- `touchmouse-agent-aarch64-apple-darwin.tar.gz` / `touchmouse-agent-x86_64-apple-darwin.tar.gz`
- `touchmouse-agent-aarch64-unknown-linux-gnu.tar.gz` / `touchmouse-agent-x86_64-unknown-linux-gnu.tar.gz`
- `touchmouse-agent-aarch64-apple-darwin.app.tar.gz` / `touchmouse-agent-x86_64-apple-darwin.app.tar.gz`（Developer ID 签名 + 公证的 `TouchMouse.app`，Apple Silicon / Intel 各一份）
- 每个资产旁附带 `.sha256` 校验文件

Windows 目前只参与 CI 编译与测试，暂不发布 Release 产物（注入后端尚未实现）。
Apple 平台签名/公证所需的 GitHub secrets 与 variables 见 [docs/release.md](docs/release.md)。

## 快速开始

### 命令行 Agent（macOS / Linux）

```bash
cd agent
cargo build --release

./target/release/tm-agent --dry-run   # 只打印收到的事件，不真正注入
./target/release/tm-agent             # 真正注入（macOS 需要辅助功能权限）
```

常用参数：

```
--local           只监听 127.0.0.1（默认监听局域网）
--port <PORT>     控制端口，默认 47653（发现端口 47654）
--token <T>       配对码；不指定则读取/生成 ~/.touchmouse/token
--name <NAME>     设备显示名，默认取主机名
--dry-run         只打印事件，不真正控制鼠标
--help            显示全部选项
```

启动后会打印**配对二维码**和 6 位配对码，并自动监听局域网。macOS 首次运行若尚未授权「辅助功能」，只会打印授权引导，不会显示二维码；授权后重新运行即可。

### macOS 菜单栏 App（推荐）

```bash
./scripts/build-menubar.sh --open
```

菜单栏出现鼠标图标，点开后按授权状态分三态：未授权「辅助功能」时只显示引导卡；
已授权但未开启「自动化」时显示二维码/配对码 + 能力表，增强手势置灰并提供「开启增强手势」；
全部授权后所有能力点亮。连接时图标变为实心。App 内置 Agent 二进制，退出时一并停止。

菜单里的「设置」可切换 15 种界面语言（跟随系统、简体中文、繁體中文、English、日本語、한국어、Bahasa Indonesia、Bahasa Melayu、Tiếng Việt、Español、Français、Italiano、Deutsch、Русский、Türkçe）
并开启「登录时启动」；「关于」里显示版本与项目链接，并可检查更新、一键下载对应架构的公证 App、校验 sha256 后替换重启。
构建脚本默认编译当前 Mac 的架构，可用 `MENUBAR_ARCH=x86_64 ./scripts/build-menubar.sh` 交叉编译 Intel 版本。
详见 [docs/onboarding.md](docs/onboarding.md)。

### Linux

```bash
./scripts/install-linux.sh   # 构建 Agent、安装到 ~/.local/bin、注册桌面入口
./scripts/verify-linux.sh    # 一键验证：构建 → 单测 → 起 Agent → 发测试输入
```

X11 与 Wayland 的注入方式、`/dev/uinput` 权限、udev 规则见 [docs/linux.md](docs/linux.md)。

### 模拟客户端（无需手机即可联调）

```bash
cd agent
cargo run --bin tm-sim -- --host 127.0.0.1 --port 47653 --token 123456
```

指针会画出圆形轨迹，然后左键点击一次。

### 测试

```bash
cd agent
cargo test
```

协议向量在 `protocol/vectors/`，由 `agent/tests/vectors.rs` 校验；向量格式见 [protocol/README.md](protocol/README.md)。

## 协议

- 线协议 v0.1：[docs/protocol.md](docs/protocol.md)
- 控制面：TCP `47653`（握手、按键、滚动、键盘、文本、手势、缩放、心跳）
- 数据面：UDP `47653`（17 字节相对指针数据报）
- 局域网发现：UDP `47654`（`TM?1` → `TM!1 | port | proto | flags | name`）

## 权限

| 平台 | 权限 | 说明 |
|---|---|---|
| macOS | 辅助功能 | 系统设置 → 隐私与安全性 → 辅助功能，勾选 TouchMouse / 运行 Agent 的终端 |
| macOS | 自动化 | 可选：允许控制 System Events（App Exposé / 切换桌面 / 显示桌面） |
| Linux X11 | `DISPLAY` | 需要正确的 X11 显示号 |
| Linux Wayland | `/dev/uinput` | 需要写权限（udev 规则见 docs/linux.md） |

## 安全

- Agent 默认只监听局域网，并要求配对码（token）；请勿在不可信网络中关闭 token 校验。
- 发现安全问题请不要在公开 Issue 中披露，见 [SECURITY.md](SECURITY.md)。

## 贡献

见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证与商标

代码以 [MIT](LICENSE) 许可发布。「TouchMouse」名称、Logo、应用图标及相关品牌标识不随
MIT 许可证授权，二次分发请改名并替换图标，详见 [TRADEMARK.md](TRADEMARK.md)。

---

**中文** | [English](README.en.md)
