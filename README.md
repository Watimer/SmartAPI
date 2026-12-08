# SmartAPI

面向 macOS 的本地 API 调试客户端，基于 Tauri 2、Vue 3、Naive UI 和 Rust 构建。

## 核心功能

- **项目管理**：多项目隔离，文件夹、接口与请求用例分层展示，重启恢复上次打开的项目。
- **请求调试**：HTTP 请求、文件上传、Bearer / Basic / API Key 认证，多环境变量与个人覆盖。
- **报文处理**：请求与响应 JSON 格式化、语法高亮、复制；响应可折叠，编辑区域可拖动调整。
- **前后置脚本**：多个 JavaScript 脚本按顺序执行，支持独立勾选、排序、格式化、断言和变量提取。
- **导入与导出**：OpenAPI 3.0 / 3.1、cURL 导入，可执行 cURL 脚本生成，以及项目 JSON 备份与恢复。
- **本地存储**：SQLite 保存项目与请求历史，敏感凭证存储于 macOS 钥匙串。

## 开发与构建

依赖 Node.js 22.12+、Rust stable 和 Xcode Command Line Tools。

```sh
npm ci
npm run tauri -- dev
```

```sh
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run mac:build
```

`npm run dev` 仅启动界面预览，不提供原生请求和存储功能。

构建产物位于 `src-tauri/target/release/bundle/`，打开 DMG 后将 SmartAPI 拖入 Applications。当前已验证 Apple Silicon、macOS 12+；构建尚未进行 Developer ID 签名与 Apple 公证。

## 使用说明

- `⌘ Enter` 发送请求，`⌘ S` 保存请求，`⌘ N` 新建请求。退出前请保存编辑。
- 使用 `{{变量名}}` 引用环境变量，例如 `{{baseUrl}}/users`。
- 脚本仅支持同步 JavaScript，暂不兼容完整 Postman `pm` API；生成 cURL 不执行前后置脚本。
- 数据目录为 `~/Library/Application Support/dev.apitool.desktop/`，兼容原 NanoAPI 数据。备份不包含钥匙串凭证，分享前请检查正文等自由文本中的敏感信息。

当前聚焦本地 HTTP 调试，暂不支持团队云同步、Mock、WebSocket / SSE 或自动更新。

## 更多文档

- [项目、环境与脚本指南](docs/scripts-and-projects.md)
- [后续功能规划](docs/apifox-replacement-roadmap.md)
- [验证记录](docs/verification.md)
