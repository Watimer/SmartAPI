# SmartAPI

面向 macOS 的本地 API 调试客户端，基于 Tauri 2、Vue 3、Naive UI 和 Rust 构建。

## 核心功能

- **项目管理**：多项目隔离，文件夹、接口与请求用例分层展示，重启恢复上次项目及选中的已保存请求。
- **多标签编辑**：无固定标签数量上限，支持横向滚动与选中标签自动定位。
- **请求调试**：HTTP 请求、文件上传、Bearer / Basic / API Key 认证，多环境变量与个人覆盖。
- **报文处理**：请求与响应 JSON 格式化、语法高亮、搜索、复制；响应可折叠，编辑区域可拖动调整。
- **参数元数据**：Query、Header、表单和环境参数支持中文名称、默认值与备注，可通过 JSON 批量编辑保留这些信息。
- **项目脚本库** 支持保存常用 JavaScript，在接口前置和后置阶段搜索、预览并添加独立副本。
- **前后置操作** 支持调用已保存的接口、等待和串行轮询，可按响应字段或 JavaScript 判断任务状态，在控制台查看各轮结果。
- **前后置脚本**：多个 JavaScript 脚本按顺序执行，支持独立勾选、排序、格式化和断言；后置成功后自动保存提取变量到运行环境个人覆盖，普通变量值直接显示。
- **导入与导出**：OpenAPI 3.0 / 3.1、Postman Collection 2.0 / 2.1、cURL 导入，可执行 cURL 脚本生成，以及项目 JSON 备份与恢复。
- **接口文档**：在“设置与备份”中按集合导出 HTML 或 Markdown，包含接口地址、认证类型、参数中文名称、默认值、备注和请求体示例；认证值与敏感字段自动隐藏。
- **本地存储**：SQLite 保存项目、成功与失败请求历史和未保存草稿，敏感凭证存储于 macOS 钥匙串。
- **macOS 视觉**：遵循 Apple Design Skill 的语义色彩、系统字体、侧栏 / 分栏布局、键盘焦点、深色模式、减少透明度和减少动态效果设置。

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
- 标签栏支持鼠标滚轮和触控板横向浏览。启动恢复选中请求的已保存定义和未保存的本地草稿，不会自动发送请求。
- 使用 `{{变量名}}` 引用环境变量，例如 `{{baseUrl}}/users`。
- 请求与响应工具栏均有独立“格式化”入口，JSON 使用 4 空格缩进。请求格式化修改正文并支持撤销，需保存请求；响应格式化仅改变显示与复制内容，保留原始响应。
- 脚本支持同步 JavaScript，兼容常用 `pm.response`、`pm.environment` 和请求正文操作，详见脚本指南；不支持完整 Postman API。生成 cURL 不执行前后置脚本。
- 数据目录为 `~/Library/Application Support/dev.apitool.desktop/`，兼容原 NanoAPI 数据。备份不包含钥匙串凭证，分享前请检查正文等自由文本中的敏感信息。

当前聚焦本地 HTTP 调试，暂不支持团队云同步、Mock、WebSocket / SSE 或自动更新。

## 更多文档

- [项目、环境与脚本指南](docs/scripts-and-projects.md)
- [后续功能规划](docs/apifox-replacement-roadmap.md)
- [验证记录](docs/verification.md)
