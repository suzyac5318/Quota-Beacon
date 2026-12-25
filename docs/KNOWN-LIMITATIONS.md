# 已知限制

- Codex 数据来自非公开只读接口，字段或认证方式可能变化。
- Antigravity（反重力）视图需用户另行安装官方 `agy` CLI（`irm https://antigravity.google/cli/install.ps1 | iex`）并完成 Google 登录；未安装或未登录时仅影响反重力视图，不影响 Codex 视图。
- Antigravity 额度和模型池结构依赖 `agy usage --json` 的输出格式；CLI 返回格式变化或网络异常时将显示不可用或旧缓存状态。
- Windows 发布包未签名，可能触发 SmartScreen。
- 本工作树、CI 和 Release 不构建 macOS；macOS 状态必须到独立 `macos` 产品线核对。
- 当前仅完成 Windows 11 实机验证。
- Claude provider 在 v1 中未启用。
- 重置机会只读取数量和到期时间，不能在应用内兑换。
- 真实额度准确性依赖 Codex 后端返回的窗口数据；应用不会根据本地 token 消耗自行估算额度。
- CSS 毛玻璃效果在 Windows WebView2 中对桌面背景的支持有限；当前设计优先保证透明圆角悬浮球的一致外观。
- 公开分发前建议补齐 Windows 代码签名。
