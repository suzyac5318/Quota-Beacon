# Quota Beacon

<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong>
</p>

[![CI](https://github.com/suzyac5318/Quota-Beacon/actions/workflows/ci.yml/badge.svg)](https://github.com/suzyac5318/Quota-Beacon/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/suzyac5318/Quota-Beacon?display_name=tag)](https://github.com/suzyac5318/Quota-Beacon/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Quota Beacon Windows（聚合版）是一款独立维护、local-first 的 Tauri 桌面悬浮工具，同时支持查看 **Codex** 与 **Antigravity（反重力）** 的真实额度、重置时间、本机 Token 汇总与可定制的额度主题。

> 当前 Windows 版本：`1.12.0`

### Codex 额度展示

<p align="center">
  <img src="docs/images/codex-100.png" width="32%" alt="Codex 100%" />
  <img src="docs/images/codex-50.png" width="32%" alt="Codex 50%" />
  <img src="docs/images/codex-7.png" width="32%" alt="Codex 7%" />
</p>

### 反重力的额度展示

<p align="center">
  <img src="docs/images/antigravity-98.png" width="32%" alt="反重力 98%" />
  <img src="docs/images/antigravity-55.png" width="32%" alt="反重力 55%" />
  <img src="docs/images/antigravity-19.png" width="32%" alt="反重力 19%" />
</p>

![Quota Beacon 额度配色系统](docs/images/quota-beacon-color-system.jpg)

![Quota Beacon 双视图与架构示意](docs/images/quota-beacon-architecture.jpg)

## 主要功能

- **双视图一键切换**：展开卡片顶部提供 Codex / 反重力双图标小胶囊，切换后与折叠圆球、101 级连续颜色主题、色卡预览同步。
- **Codex 视图**：每 10 秒刷新真实额度，展示 5 小时额度、周额度、重置时间、重置机会、本机 Codex 会话 Token 汇总，并支持多账号切换与管理。
- **反重力（Antigravity）视图**：通过官方 `agy` CLI 无窗口静默查询，每 90 秒独立刷新并与 Codex 链路解耦（支持本地快照缓存秒显），展示 Gemini 与 Claude / GPT 模型池 5 小时与周额度、重置时间及最低 5 小时主进度。
- **桌面悬浮交互**：空闲时折叠为悬浮圆球，悬停展开；支持拖动、置顶、锁定、系统托盘控制、中/英双语切换、色彩预览与调色盘编辑。
- **性能与隐私**：内置防后台节流优化，减少失焦后冷唤醒掉帧；异常时显示不可用或旧数据状态，不根据本地数据估算或伪造额度，不包含遥测、分析或第三方追踪。

## 平台状态

| 平台 | 发布包 | 分支 / 入口 | 验证状态 |
| --- | --- | --- | --- |
| Windows | unsigned 免安装 ZIP（下载解压即用） | `Windows`（[下载最新 Windows 版](https://github.com/suzyac5318/Quota-Beacon/releases/latest)） | Windows 11 实机验证 |
| macOS | 独立维护（最新公开版 `v1.9.9`） | [`macos` 分支](https://github.com/suzyac5318/Quota-Beacon/tree/macos) · [下载 `macos-v1.9.9`](https://github.com/suzyac5318/Quota-Beacon/releases/tag/macos-v1.9.9) | 由 `macos` 分支独立发布 |

本分支只维护 Windows。macOS 使用独立的 `macos` 分支、`macos-v*` 标签、macOS CI 和 macOS Release，不从本分支构建或发布。

## 下载与安装（Windows 10/11 x64 免安装便携版）

本项目提供**免安装便携版 ZIP**，下载解压后双击即可运行，无需安装程序、管理员权限、Node.js 或 Rust。

1. 前往 [GitHub Releases](https://github.com/suzyac5318/Quota-Beacon/releases) 下载标题为 `Quota Beacon Windows v...` 的最新版本中的 `quota-beacon-windows-unsigned.zip` 与同名 `.sha256` 文件。
2. （可选但推荐）使用 PowerShell 校验压缩包 SHA-256 与 `.sha256` 文件一致：

   ```powershell
   Get-FileHash .\quota-beacon-windows-unsigned.zip -Algorithm SHA256
   ```

3. **完整解压** ZIP 到一个可写目录（请勿直接在压缩包内双击运行），然后双击 `Quota-Beacon.exe` 启动。
4. **环境要求**：Windows 10/11 x64 及 Microsoft Edge WebView2 Runtime（Windows 11 通常自带；如缺少请从 [Microsoft 官方页面](https://developer.microsoft.com/microsoft-edge/webview2/) 安装）。
5. **未签名提示**：当前构建未签名，首次启动 Windows 可能显示“未知发布者”或 SmartScreen 提示；确认下载来源是本仓库 Release 且哈希一致后，点击“更多信息 → 仍要运行”。
6. **数据与升级**：设置、账号库和额度快照缓存保存在 Windows 用户数据目录，不随程序文件夹删除。升级或替换前请先从系统托盘退出程序；若开启了开机自启，移动程序目录前先关闭再重新开启。

更多边界和已知限制见 [发布说明](docs/RELEASE.md) 与 [已知限制](docs/KNOWN-LIMITATIONS.md)。

## 配置额度来源与使用说明

### 使用 Codex 额度

在同一台 Windows 电脑登录 Codex Desktop，启动 Quota Beacon 即可自动读取并每 10 秒刷新真实额度。点击展开卡片左上角胶囊可打开多账号管理弹窗，添加、重命名或切换已保存的账号。

### 使用反重力（Antigravity）额度（可选）

反重力视图通过官方 `agy` CLI 只读查询额度。未安装或未登录 `agy` 不会影响 Codex 视图的正常使用。

1. 在 PowerShell 中安装官方 `agy` CLI：

   ```powershell
   irm https://antigravity.google/cli/install.ps1 | iex
   ```

2. 在终端运行 `agy`（或 `agy login`）完成一次 Google 账号登录。
3. 程序查找顺序为：环境变量 `AGY_CLI_PATH` → `%LOCALAPPDATA%\agy\bin\agy.exe` → `PATH` 中的 `agy.exe`。

### 日常交互速览

- **展开 / 折叠**：悬停圆球展开，移开鼠标自动折叠。
- **切换视图**：点击展开卡片顶部的 Codex / 反重力双图标胶囊。
- **账号管理**：在 Codex 视图下点击左上角胶囊。
- **语言与置顶**：点击卡片右上角按钮切换中/英文与窗口置顶。
- **色卡预览**：点击卡片右下角图标进入 `0–100%` 颜色预览，再次点击、点击“完成”或关闭控制窗退出，自动恢复最新真实额度与原有置顶状态。
- **系统托盘**：右键任务栏托盘图标可锁定位置、开关开机自启或退出程序。

## 工作方式与隐私边界

- **Codex**：只使用本机既有的 Codex Desktop 登录状态，向额度服务发起只读查询。
- **Antigravity**：只通过本机官方 `agy usage --json` 子进程无窗口发起只读查询，不读取或保存 Google 账号凭据与 Token。
- 应用不会兑换重置机会、修改账户设置，也不会持久化 Token、账号 ID、提示词、聊天内容、原始额度响应或本机认证路径。

浏览器预览使用 mock 数据；真实额度读取只能在已登录对应客户端的 Tauri 桌面环境验证。详细说明见 [PRIVACY.md](PRIVACY.md) 与 [SECURITY.md](SECURITY.md)。发现安全问题时，请使用仓库的[私密安全报告](https://github.com/suzyac5318/Quota-Beacon/security/advisories/new)，不要在公开 Issue 中提交敏感信息。

## 开发

前置条件：Windows、Node.js 20+、Rust stable，以及 Windows 所需的 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。

```bash
npm install
npm test
npm run build
npm run tauri dev
```

浏览器开发模式只使用 mock 数据。桌面构建使用：

```bash
npm run package:portable
```

贡献代码前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。不要提交本机凭据、`.codex`、`.env*`、个人截图、`node_modules`、构建输出或安装包。

## 发布

GitHub Actions 会在 push/PR 时执行前端与 Windows 桌面检查。只有 `Windows` 分支上的 `windows-v*` 标签可生成 Windows 工件；版本提交使用 `windows-v<版本>: <说明>`。Release 标题固定为 `Quota Beacon Windows v<版本>`，且只能包含 Windows ZIP 与 SHA-256。维护流程见 [GitHub 发布清单](docs/GITHUB-RELEASE-CHECKLIST.md)。

## 衍生项目、许可证与商标

Quota Beacon 是非官方社区项目，与 OpenAI、Google 不存在隶属、认可或赞助关系。

Quota Beacon 基于上游开源项目衍生并独立维护。上游来源、贡献边界与许可要求见 [UPSTREAM-NOTICE.md](UPSTREAM-NOTICE.md)，代码按 [MIT License](LICENSE) 分发。

OpenAI、ChatGPT、Codex、Google 与 Antigravity 是其各自权利人的商标或产品名称。本项目仅为说明兼容性而引用这些名称与标识，不代表官方认可或合作关系。
