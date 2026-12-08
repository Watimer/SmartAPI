# v0.2.5 实际请求样式

- 参考截图改为 URL → Header → Body → 请求代码的纵向结构。Body 默认原文，格式化/复制按钮与标题同列；Header 名称列占 20%。
- 代码区保留四种已实现语言，显示对应 cURL / Fetch / urllib3 / HTTP/1.1 类型。新增行号、字符串高亮、长行换行和独立复制按钮，不新增语言生成器。
- 浏览器示例验证 Body 格式化后可无损返回原文，语言切换同步更新类型标识与代码；截图 ui-actual-request-style.png。

# v0.2.4 响应详情

- 前端 23 项测试、Rust 22 项测试、Clippy 通过；新增生成的 cURL 脚本向本地 HTTP 服务实际发送测试，单引号和命令替换文本保持字面值。
- 校验开关并入响应摘要栏，浏览器验证切换期望状态码后通过/失败状态正确更新；1100×720 下摘要栏保持紧凑，标签可横向滚动。
- Cookie 解析保留重复名称、值中的等号和 Expires 中的逗号；展示 Domain、Path、安全与过期属性，不维护自动 Cookie jar。
- 实际请求从构建后的 reqwest 请求采集，位于前置脚本和变量解析之后。HTTP 测试核对 URL、JSON 正文与 Basic 认证，执行链测试核对前置修改后的 Query。
- 快照仅当前会话保留；历史没有快照时明确提示，不从当前配置伪造。没有采集传输层默认头、TLS、HTTP/2 帧或逐跳重定向。
- 生成代码支持 Shell、JavaScript、Python、HTTP；正文超过 256 KiB 或流式上传则明确拒绝生成。响应校验仅期望状态码和本次脚本断言，不是 JSON Schema 校验。
- 浏览器示例数据验证 Cookie、实际请求、代码切换及校验通过/失败；1100×720 无页面横向溢出。没有访问截图内业务地址或重启原生客户端。

# v0.2.3 紧凑工作区验证

- 浏览器使用临时响应示例验证 Body / Headers 切换、响应折叠与展开，未调用真实业务接口。
- 1440×1000 下，折叠响应使请求编辑区从 520px 扩展到 815px，请求正文不丢失；cURL 与配置标签位于同一行。
- 1100×720 下，响应标签与状态指标无重叠，页面无横向溢出。
- 截图：ui-compact-workspace.png（示例数据）。未重启或操作用户已运行的原生客户端。

# v0.2.2 更正验证

本版已移除 v0.2.1 的本机 Shell 执行器。下方历史记录中的 Shell 执行功能不再适用于当前版本。

- 前端 19 项测试通过（含旧 Shell 文本保留但禁用的迁移测试），TypeScript 检查和生产构建通过。
- Rust 22 项测试通过：生成 .sh 文件、校验预览一致性及 0700 权限，直接执行文件向本地 HTTP 服务发送请求，验证重复 Query、认证和含单引号、$(pwd) 的 JSON 正文保持字面值，响应为 OK。
- 保留 JavaScript 前后置处理和参数格式化。未重启用户正在使用的客户端。

# 验证记录

日期：2026-12-08；平台：Apple Silicon macOS；本地开发构建。

## UI 与报文格式化更新

- 前端测试扩展为 13 项，新增 JSON 缩进/压缩、数字精度、重复键、转义、变量字符串、非法/超限/深层输入与安全高亮测试。
- 浏览器交互检查：请求格式化→压缩→撤销完整通过；非法 JSON 保持原文并提示；响应原文/格式化切换、复制数据、HTML 字符安全显示、截断内容禁用格式化通过。
- 在 1200×880 与 960×640 视口检查，无整页横向溢出，最小窗口下响应标题仍可见。
- 界面截图：`ui-apple-style.png`。本轮 UI 检查在浏览器进行，以下原生 HTTP/钥匙串检查属于首版验证，未将浏览器检查当作原生网络测试。
- 本轮 TypeScript/Vite 生产构建、更新后的 macOS `.app` / `.dmg` 打包通过；保留原版本号 0.1.0，安装包已更新。

## 首版自动检查

首版执行结果：Vitest 8 项通过；Rust 10 项通过；TypeScript/Vite 构建通过；Clippy 通过。macOS `.app` 与 `.dmg` 构建成功，DMG 经 `hdiutil verify` 校验有效。应用约 7.57 MiB，DMG 约 2.97 MiB；这两个数字是打包大小，不是运行内存。

- TypeScript 严格类型检查和 Vite 生产构建。
- Vitest：cURL 引号、JSON、Basic 密码、文件表单、拒绝危险/不支持参数、Content-Type 顺序、OpenAPI JSON/YAML、引用与参数覆盖、备份格式校验。
- Rust：环境变量替换、敏感字段及响应 Cookie 的凭证处理、SQLite 重启恢复、历史分页/200 条淘汰与孤立缓存清理。
- Rust 真实 loopback HTTP：JSON/Query/Basic Auth 的线上字节、multipart 文件上传、大响应有限预览与完整落盘、取消、超时、禁用重定向和响应大小上限。
- Clippy 全目标检查。

## 界面检查

- 浏览器预览：请求编辑/保存、cURL 预览/确认导入、环境编辑/重新打开保留数据；窗口未出现水平溢出。
- 打包后的 macOS 应用：成功启动；本地 `/health` 请求返回 200；8 MiB 响应提示只预览 256 KiB；`/slow` 取消后显示“请求已取消”。
- 原生 Bearer 认证：使用明确的测试 Token，服务端回显正确 Authorization。
- 原生保存后查询 SQLite：工作区包含钥匙串引用，不含测试 Token 明文。
- 退出并启动最终构建：集合成功恢复；不重新填写 Token 即可发送原请求，服务端回显正确 Bearer，验证钥匙串跨进程恢复。

## 说明

构建工具提示当前 Command Line Tools SDKSettings.json 无法解析，但编译和链接成功。当前没有 Developer ID 签名/公证。上述测试不代表企业网络、实际业务项目迁移或性能基线验收。

测试服务会回显请求 Header，仅应使用测试凭证。取消/超时不能撤销服务端已经接受的操作。
# v0.2 项目与脚本验证（2026-12-08）

- `npm run mac:build`：成功生成 v0.2.0 Apple Silicon `.app`（8.32 MiB）和 `.dmg`（3.34 MiB）；Info.plist 版本为 0.2.0；`hdiutil verify` 校验有效。未配置 Developer ID 签名/公证。

- `npm test`：16 项通过（原有导入与格式化、旧目录迁移、层级显示、备份循环检测与恢复脚本默认禁用）。
- `npm run build`：Vue/TypeScript 检查和 Vite 生产构建通过。
- `cargo test --manifest-path src-tauri/Cargo.toml`：20 项通过；新增覆盖项目数据/历史/响应访问隔离、原样迁移钥匙串引用、迁移备份及失败回滚、前置失败零 HTTP 连接、前置→HTTP→后置顺序、Token 提取、后置失败保留响应、死循环/取消/内存限制、截断正文拒绝读取、并发 VM 变量隔离。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`：通过。系统链接器仍输出已有的 SDKSettings.json 解析警告，该链接器警告不受 `-D warnings` 控制。
- Playwright 浏览器预览：前/后置示例编辑、启用开关、新建/切换项目后保留未保存脚本、多级目录创建和改名/移动、个人覆盖保存与来源展示、新请求继承项目超时设置通过。
- 检查 1200×880 和 960×640 布局，960 宽时页面无横向溢出；截图 `docs/ui-projects-scripts.png`。浏览器预览没有原生 HTTP 能力，HTTP/脚本流程由 Rust 本地 TCP 集成测试验证，不将预览当作原生端到端验收。
- 本轮没有退出用户已打开的旧版客户端，也没有直接改写真实用户数据目录。真实数据库迁移将在首次启动新版时进行；测试使用临时数据库，保留已有项目与钥匙串。
- 没有进行实际团队协作、完整 Apifox 项目迁移、长期压力测试、Intel 构建或 Developer ID 签名/公证。

# v0.2.1 Shell 与参数格式化验证（2026-12-08）

- `npm run mac:build` 成功生成 Apple Silicon v0.2.1 `.app`（8.41 MiB）和 `.dmg`（3.39 MiB）；`hdiutil verify` 校验有效。仍为未配置 Developer ID 签名/公证的本地构建。

- 前端18项测试、TypeScript/Vite生产构建通过；Rust25项测试和 Clippy `-D warnings` 通过。仍有系统链接器 SDKSettings.json 的既有警告。
- 实际启动 `/bin/zsh` 验证 pwd 工作目录、stdout/stderr 和退出码7；取消/超时后同进程组的延迟写文件未发生；输出超过256 KiB终止；环境值中的 `$(...)` 不作为源码执行，日志隐藏其值。
- 实际执行导出的 cURL 请求受控本地 TCP 服务，校验重复 Query、空格编码、假 Bearer Token、JSON Body 中单引号和命令替换文本按原值发送。另用真实 Shell 校验单引号、反引号、换行及 `$()` 转义。
- Playwright 验证参数数组格式化与应用、重复key/禁用状态保留、单个 JSON 参数值格式化后大整数保真、非法输入不覆盖原参数；验证 Shell 模式、pwd 示例和执行入口，浏览器明确提示仅原生客户端可执行。
- 检查1200×880与960×640布局，窄窗口无页面横向溢出，执行按钮可访问；截图 `docs/ui-shell-parameters.png`。
- 本轮真实命令执行验证在 Rust 集成测试中完成；浏览器是预览验证，没有把 mock 结果当原生执行。没有重启用户已运行的客户端、执行用户脚本或改写用户项目数据。

