# 发布流程

`v*` 标签触发 [`.github/workflows/release.yml`](../.github/workflows/release.yml)：

1. **build 矩阵**：macOS arm64 / x86_64 与 Linux x86_64 / arm64 构建 `tm-agent`、`tm-sim`
   （Linux 归档附带托盘脚本与 `.desktop`），生成 tar.gz 与 `.sha256` 并上传 GitHub Release；
2. **macos-notarize**：矩阵覆盖 macOS arm64（`macos-15`）与 Intel x86_64（`macos-15-intel`）。
   两边各自导入同一张 Developer ID 证书，构建并签名对应架构的 `TouchMouse.app`，
   用 App Store Connect API Key 公证并 staple，然后把签名后的二进制与公证后的
   `.app.tar.gz` 覆盖上传到 Release；
3. **homebrew**：读取 Release 的 `.sha256`，更新 `Formula/touchmouse-agent.rb` 与
   `Casks/touchmouse.rb` 的版本号和哈希，提交到 `main`。

## 需要配置的 GitHub Secrets / Variables

在仓库 `Settings → Secrets and variables → Actions` 中配置（`AgentIndicator` 仓库已有同名用途的配置，可直接复用同一套证书与密钥）：

Secrets：

| 名称 | 内容 |
|---|---|
| `TM_CERT_P12` | Developer ID Application 证书（含私钥）导出的 `.p12` 的 base64 |
| `TM_CERT_PASSWORD` | `.p12` 导出密码 |
| `TM_NOTARY_KEY` | App Store Connect API Key（`.p8`）的 base64 |
| `TM_NOTARY_KEY_ID` | API Key 的 Key ID |
| `TM_NOTARY_ISSUER_ID` | API Key 的 Issuer ID |

Variables：

| 名称 | 示例 |
|---|---|
| `TM_TEAM_ID` | `XXXXXXXXXX` |
| `TM_SIGN_IDENTITY` | `Developer ID Application: Your Name (XXXXXXXXXX)` |

导出证书（本机钥匙串里已有 Developer ID Application 时）：

```bash
# 打开 钥匙串访问 → 我的证书 → 导出 Developer ID Application 为 .p12，设置密码；
# 或者命令行导出全部身份：
security export -k ~/Library/Keychains/login.keychain-db \
  -t identities -f pkcs12 -P '<p12-password>' -o /tmp/touchmouse-cert.p12

base64 -i /tmp/touchmouse-cert.p12 | gh secret set TM_CERT_P12 -R DuRunzhe/touchmouse-agent
gh secret set TM_CERT_PASSWORD -R DuRunzhe/touchmouse-agent --body '<p12-password>'
base64 -i ~/.appstoreconnect/private_keys/AuthKey_<KEY_ID>.p8 \
  | gh secret set TM_NOTARY_KEY -R DuRunzhe/touchmouse-agent
gh secret set TM_NOTARY_KEY_ID -R DuRunzhe/touchmouse-agent --body '<KEY_ID>'
gh secret set TM_NOTARY_ISSUER_ID -R DuRunzhe/touchmouse-agent --body '<ISSUER_ID>'
gh variable set TM_TEAM_ID -R DuRunzhe/touchmouse-agent --body '<TEAM_ID>'
gh variable set TM_SIGN_IDENTITY -R DuRunzhe/touchmouse-agent \
  --body 'Developer ID Application: Your Name (TEAM_ID)'
```

## 发布一个新版本

```bash
# 确认 main 已推送、CI 通过
git tag -a v0.0.1 -m "TouchMouse Agent v0.0.1"
git push origin v0.0.1
```

推送后查看 Actions：

```bash
gh run list -R DuRunzhe/touchmouse-agent --limit 5
gh run watch -R DuRunzhe/touchmouse-agent
```

homebrew job 会自动更新公式与 Cask 的版本号和 sha256，不需要手动改。

## 本地签名 / 公证校验

```bash
# 用本机 Developer ID 构建并签名（不公证）
VERSION=0.0.1 TM_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
  scripts/package-macos-app.sh

# 完整签名 + 公证 + staple（需要 API Key 或 notarytool profile）
TM_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
TM_NOTARY_KEY_FILE=~/.appstoreconnect/private_keys/AuthKey_XXXX.p8 \
TM_NOTARY_KEY_ID=XXXX TM_NOTARY_ISSUER_ID=uuid \
  scripts/notarize-macos-app.sh
```

## 首次发布前

公式与 Cask 里的 `sha256` 仍是占位符，直到第一次 `v*` 发布由 `homebrew` job 填充。
在第一次发布前，`brew install` 会因哈希不匹配而失败，这是预期的。


## 安全注意

- **不要**把 `.p12`、`.p8`、证书密码或 API Key 提交到仓库；`.gitignore` 已排除常见证书/密钥后缀。
- 证书和密钥只保存在 GitHub Actions Secrets（GitHub 加密存储）。`ci.yml` 含 `pull_request` 触发，但不引用任何 secrets，
  外部 fork 的 PR 无法读取；`release.yml` 只在 `v*` 标签（需要写权限）触发。
- 签名/公证 job 只在执行相应步骤时把 secrets 注入该步骤的环境变量，不在整个 job 范围内暴露；
  每个 job 在临时的 GitHub-hosted macOS runner 上运行，结束后会删除临时 p12/p8 文件和临时 keychain。
- 证书 p12 使用随机强密码（密码本身也只存在 GitHub Secrets 中）。本地导出文件用完后立即删除。
- 轮换证书或密码时：重新导出 p12，更新 `TM_CERT_P12` 和 `TM_CERT_PASSWORD` 即可，无需改工作流。
- 进一步加固可考虑把这两个 secrets 放进带「Required reviewers」的 GitHub Environment，只允许受保护的发布任务读取。
