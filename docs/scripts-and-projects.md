# 项目、环境与前后置脚本

## v0.2.2：生成可执行 cURL 脚本

点击请求配置标签栏右侧“cURL”，预览完整脚本，选择“复制脚本”或“导出 .sh”。导出文件包含 `#!/bin/sh`，权限为仅当前用户可读、写、执行（0700）。在终端运行 `./request.sh` 或 `sh request.sh`。

生成时固定请求及环境快照，复制与导出使用同一份配置。包含启用的 Query、Headers、认证、请求体、超时和重定向选项，保留重复参数并转义 Shell 特殊字符。未定义变量会阻止生成。

生成、复制和导出不会发送 HTTP 请求，也不会运行前后置 JavaScript，因此不包含前置动态修改。内容可能包含认证值，分享前检查。Multipart 特殊字段名和携带正文的 HEAD 会明确拒绝导出；curl 与 reqwest 的代理、默认请求头和重定向策略可能存在差异。

已移除本机 Shell 执行器。此前保存的 Shell 文本保留但禁用，需手动改写并确认为 JavaScript 后才能启用前后置处理。

## 请求参数格式化

Query、Headers、表单和环境参数区域提供“JSON 批量编辑 / 格式化”。每一项保存 `key`、`value`、`enabled`，以及可选的中文名称 `name`、默认值 `defaultValue`、备注 `description`、敏感标记 `secret` 和文件标记 `file`，因此不会丢失重复 key、原始顺序、禁用项和参数说明。`value` 仍是本次实际发送值，`defaultValue` 只描述接口默认值，不会自动覆盖已填写的 value。点击“格式化”或“压缩”，再“应用参数”；解析或类型校验失败时不覆盖原参数，取消编辑保持原值。

每个非文件参数右侧的代码图标可展开参数值编辑器，支持 JSON 格式化/压缩/撤销。参数值始终是字符串，JSON 大整数不经过浮点重序列化。非 JSON 值保持原文并显示格式错误；不会把普通文本擅自转换为 JSON。Body 仍使用原有格式化编辑器。

## macOS 界面规范

界面按 Apple Design Skill 的 Tauri 映射实现。侧栏使用分组背景和清晰的选中态，内容区保持白色或深色内容层；顶部栏、标签栏、响应工具栏和提示使用轻量材质。颜色通过语义 CSS 变量适配浅色与深色外观，输入控件保留键盘焦点环，图标按钮保持 macOS 最小命中区域。系统启用“减少透明度”或“减少动态效果”时，界面会关闭模糊和过渡动画。

## 项目与环境

左侧项目选择器可切换项目，右侧加号新建项目，省略号重命名。每个项目的请求、目录、变量、环境和历史独立。当前项目有运行中的请求时禁止切换；其他项目的标签和未保存编辑在本次进程中保留。未保存请求会自动写入本地草稿表，重新启动后恢复为可编辑标签，保存或主动关闭后清理草稿。项目归属是本地数据隔离，不是团队权限控制。

目录设置支持名称、父目录、同级上移/下移。移动和重命名不改变请求引用；删除目录会删除全部子目录与其中请求，确认框说明范围。请求顶部的目录选择器支持移动请求。

变量优先级：**项目默认 → 当前环境 → 个人覆盖 → 本次脚本临时变量**。每层只采用启用且非空名称的条目，同层同名时最后一条生效。禁用覆盖条目会露出低优先级值。环境窗口的“变量生效来源”显示最终来源，不暴露值。“项目默认变量”页可设置新请求默认超时和重定向策略；不会改写已有请求。

发送时复制项目和环境配置。之后修改环境、切换环境不会改变已经启动的请求。个人覆盖是本机配置层，当前尚无共享服务器。历史分页、删除和缓存读取都带项目标识；200 条/500 MiB 是所有项目合计的缓存上限。

## 项目脚本库

点击左侧栏的“脚本库”，可以新建、按名称搜索、预览、编辑和删除当前项目的 JavaScript 脚本。也可以打开接口的“脚本”页，选中已有脚本，点击“存入脚本库”。保存到库时不会同时保存接口。每个项目内的库脚本名称不能重复，单个脚本最多 64 KiB。

在接口的“脚本”页选中“前置执行”或“后置执行”，点击“从脚本库选择”。预览源码后，点击“添加到前置脚本”或“添加到后置脚本”。新副本会追加到当前阶段末尾并默认勾选。请检查“发送时执行”总开关并保存接口。

编辑或删除库脚本不会改变已添加的副本，修改接口中的副本也不会更新脚本库。同一脚本可以添加到任一阶段，使用 `pm.response` 或 `api.response` 的脚本应放在后置阶段。

## 启用与执行顺序

打开请求的“脚本”页，选择“前置执行”或“后置执行”，点击“新增操作”添加 JavaScript、接口调用、接口轮询或等待。开启“发送时执行”并保存。每阶段最多 20 项，可分别勾选、上移、下移和删除。执行时跳过未勾选的操作和空白 JavaScript。新请求和从备份恢复的请求默认关闭执行总开关，请检查脚本和目标接口后再启用。

“格式化”使用四个空格缩进，只解析排版，不执行代码；语法错误保留原文并显示错误。格式化器首次使用时按需加载。旧单脚本显示为“原有脚本”，旧 Shell 保留且禁用；确认改写为 JavaScript 后才能勾选。新脚本列表需要 v0.4.0 及以上版本读取。

执行顺序：固定环境快照 → 按列表顺序执行前置脚本 → 变量替换与请求校验 → HTTP → 按列表顺序执行后置脚本 → 展示响应和按脚本名称区分的执行报告。通过 api.variables 传递步骤间变量，前一步的请求修改也传给后一步；JavaScript 局部变量、函数和全局对象不共享。

- 前置异常、超时、取消或失败断言阻止主 HTTP 请求发送。
- HTTP 连接失败或取消时没有完整响应，不运行后置脚本。
- 后置异常或失败断言停止剩余脚本，保留状态、响应正文、缓存和历史，不自动重试；全部后置脚本成功后才提供待写回变量，不提供部分成功的提取值。
- JavaScript SDK 只修改本次执行副本；已保存请求和环境不会自动改变。
- 后置成功且全部断言通过时，新增/改变的变量自动保存到本次运行环境的“个人覆盖”，供后续请求引用。项目默认变量和环境值不变；当前环境切换不会改变写回目标，原环境已删除则拒绝写回。保存失败可在控制台点击“保存到个人覆盖”重试，无需重发 HTTP 请求。
- 日志、断言报告和待写回变量只保留当前会话，不写历史；历史保留原始请求定义、HTTP 状态结果或失败类型与原因，而非可完整重放的运行快照。网络失败、超时、取消、前置失败和 HTTP 4xx/5xx 都会留下历史条目，便于确认是否需要重试。

## 任务下发后轮询状态

例如，下发接口返回 `{"success":true,"data":{"taskCode":"T001"}}`，查询接口返回 `{"data":{"taskCode":"T001","status":"RUNNING","message":"执行中"}}`。以下字段名仅用于示例，请按实际协议调整。

1. 在同一项目保存查询接口，在 URL、启用的请求参数、请求头或正文中引用 `{{taskCode}}`。例如，JSON 正文可填 `{"taskCode":"{{taskCode}}"}`。轮询会重复发送这个接口，请选择可安全重复调用的查询操作。
2. 在下发接口的“后置执行”中先新增 JavaScript，校验业务成功并提取编号。

```javascript
const result = pm.response.json();
api.assert(result?.success === true, '任务下发失败');
const code = result.data?.taskCode;
api.assert(typeof code === 'string' && code.trim().length > 0, '未返回任务编号');
pm.environment.set('taskCode', code);
```

3. 再新增“接口轮询”，选择已保存的查询接口。默认校验本次脚本写入的 `taskCode` 与查询响应的 `$.data.taskCode` 一致。只存在历史环境值时停止。查询协议不含任务编号时可关闭此项，请自行确认返回的是本次任务。
4. 在“条件判断”中配置状态。默认检查 `$.data.status`，`FAILED` 停止，`SUCCESS` 继续后面的操作，`RUNNING` 等待下一轮。失败优先于成功，未匹配、编号不符、JSON 无效都停止。路径支持根节点 `$`、点分字段和数组下标，如 `$.data.items[0].status`。可选的结果说明路径用于展示提示信息。
5. 开启“发送时执行”并保存。后续 JavaScript 的 `pm.response` 读取最近一次成功的子接口响应，等待操作不改变它。主请求发出后，后置阶段从主响应开始。响应 Body、实际请求和历史始终保留主请求的结果。

复杂条件可切换到“JavaScript 判断”。每次查询须调用一次 `api.poll.success`、`api.poll.fail` 或 `api.poll.retry`。脚本抛错、断言失败或没有给出决定时停止。仅成功轮次的变量修改传给后续步骤。

```javascript
const data = pm.response.json().data;
if (data?.status === 'SUCCESS') api.poll.success('完成');
else if (data?.status === 'RUNNING') api.poll.retry('仍在执行');
else api.poll.fail(data?.message || '任务失败或状态未知');
```

### 执行范围与限制

- 发送时固定当前环境和直接引用的已保存接口配置。子接口共享本次变量，跳过自身的前后置操作，避免递归。目标失效或引用自身会在主请求发送前报错。主接口 HTTP 非 2xx 时不会发起后置子请求，HTTP 2xx 内的业务失败需由前一步断言识别。
- “接口调用”只发一次，沿用目标超时。“等待”可配置 0 至 3600000 毫秒。轮询默认立即查询，每轮结束后等待 2000 毫秒，单次超时 10 秒，总超时 180 秒，首次等待也计入总时间。总超时最多 3600 秒。
- 网络异常、单次超时、HTTP 408、429 和 5xx 默认最多连续重试 3 次。正常响应会重置连续异常次数。重试仅针对查询，不会重发主任务。超时或点击“取消”会停止本地流程，远端任务可能仍在执行，请核实状态后再决定是否重新下发。
- 子接口响应上限为 256 KiB。执行中和控制台展示最近 100 条操作记录，可展开查看请求和响应预览，每段正文最多 4096 个字符。预览可能包含敏感内容，分享前请检查。子请求不单独写入历史或响应缓存。

## SDK

本节 SDK 专用于同步 JavaScript。不提供完整 `pm.*` 兼容层。

从 v0.4.3 起兼容以下导入脚本接口：

- `pm.response.json()`、`text()`、`code`、`responseTime`：复用响应读取与大小限制。
- `pm.environment.get/set/unset()`、`pm.variables.get/set/unset()`：映射到本次执行的合并变量，与 `api.variables` 一致；v0.4.4 起，全部后置脚本成功后自动保存新增/改变的变量到运行环境个人覆盖。`unset` 仅删除本次执行副本，不删除持久环境变量。
- `pm.request.body.raw`：读取或修改本次请求正文；`pm.request.method` 只读。
- `pm.test(name, callback)`：复用同步断言报告，可在回调中使用 `api.assert()`。

`pm.expect`、`pm.execution.setNextRequest`、`pm.sendRequest` 和其他未列出的接口暂不支持，会明确报错，不会静默跳过。可将 `pm.expect(value).to.equal(expected)` 改为 `api.assert(value === expected)`。此兼容范围不包含 Postman 的独立变量作用域和自动环境写回语义。

| API | 语义 |
| --- | --- |
| `api.variables.get(name)` | 读取合并后的变量，不存在返回 undefined |
| `api.variables.set(name, value)` | 设置本次执行临时变量，值转字符串 |
| `api.variables.unset(name)` | 从本次执行快照移除；不会删除持久环境值 |
| `api.request` | 请求副本。前置允许修改 url、method、headers、query、body、bodyKind、auth；其他修改不会用于发送 |
| `api.response.status / elapsed / size` | HTTP 状态、HTTP 阶段耗时毫秒、原始响应字节数；仅后置可用 |
| `api.response.headers` / `header(name)` | 响应头数组 / 按名称取首个值 |
| `api.response.text()` / `json()` | 正文字符串 / JSON 解析结果。二进制、压缩或截断响应拒绝读取，避免误用残缺内容 |
| `api.assert(condition, message?)` | 条件为假则抛异常 |
| `api.test(name, callback)` | 捕获回调异常并记录断言，返回 false 也视为失败；回调必须同步 |
| `console.log/info/warn/error(...)`、`api.log(...)` | 输出执行日志 |

数组参数采用 `{ key, value, enabled }` 结构。请求体和 URL 内使用 `{{name}}` 是字面替换，需自己保证 JSON 转义和路径编码。推荐由脚本 `JSON.stringify` 生成 JSON 体。

### 前置：时间戳与 JSON 请求体

```js
api.variables.set('timestamp', String(Date.now()));
api.request.headers.push({ key: 'X-Request-Time', value: '{{timestamp}}', enabled: true });
api.request.method = 'POST';
api.request.bodyKind = 'json';
api.request.body = JSON.stringify({ name: '测试用户', timestamp: api.variables.get('timestamp') });
```

### 后置：登录断言与 Token 提取

```js
api.test('登录成功', () => {
  api.assert(api.response.status === 200, '登录状态异常');
});
const data = api.response.json();
api.assert(typeof data.token === 'string' && data.token.length > 0, '缺少 token');
api.variables.set('token', data.token);
console.log('Token 已提取，全部后置脚本成功后自动保存');
```

根据接口实际结构调整 `data.token`。成功保存到个人覆盖后，后续请求 Bearer Token 可填写 `{{token}}`。若断言失败，不生成可写回变量。

## 资源与边界

JavaScript 每个脚本独立 QuickJS runtime：每项最多 64 KiB，执行约 1 秒（解释器中断点检查）、JS 堆16 MiB、栈256 KiB、序列化输出2 MiB、日志最多100条且每条2000字符、断言最多100条。支持取消。引擎运行在后台阻塞线程，不在 WebView 中 eval；这是 VM 沙箱，不是独立 OS 进程。

不提供 `require`、文件系统、系统进程、fetch、定时器或宿主模块加载。Promise/异步任务不调度，不支持 npm 包、CryptoJS、额外 HTTP 请求或完整 Postman 脚本。请求文件上传必须由原请求配置，脚本不能更换文件路径。HTTP 超时独立计算，多脚本总耗时随勾选项数量累加。

普通变量（例如新提取的坐标）在日志和提取结果中直接显示；Token、密码等敏感名称，以及已有非空且标记敏感的变量仍隐藏并按敏感值存储。导入时标记敏感的空占位变量不会使新提取的普通值自动变为敏感。脱敏采用精确匹配，不能识别任意编码、拼接或未标记响应正文中的秘密。脚本源码属于普通配置，会随备份导出；不要硬编码密钥。

## 数据迁移与回退

首次启动升级版先对 SQLite 执行 `VACUUM INTO before-projects.sqlite`，再在事务中建立 projects 表、默认项目、history.project_id 和索引，成功后更新数据库版本。旧 workspace JSON 和钥匙串引用原样保留，旧历史归属默认项目；目录名称在加载时转换为确定性的稳定 ID，下一次保存写入目录元数据。新增实体在后续合约阶段继续拆表。

迁移失败时 SQLite 事务回滚，客户端显示错误，不创建空工作区覆盖旧数据。快照存在时不会覆盖。快照仍可能含旧 URL/正文和凭证引用，应与本机数据一样保护。

回退到 v0.1：先保存编辑并退出所有 NanoAPI 及旧版 apitool 进程；备份当前整个数据目录，再将迁移前快照复制为 `apitool.sqlite`，移走当前 `apitool.sqlite-wal` / `apitool.sqlite-shm`（若存在），再启动旧版。回退会丢弃升级后的修改；钥匙串必须保留，已被淘汰的历史缓存不能由数据库快照恢复。不要并行运行新旧版本写同一数据目录。

导入接口支持 OpenAPI 3.0/3.1、Postman Collection 2.0/2.1 和 cURL。Postman 的目录、Query、Header、基础认证、Bearer、API Key、表单、原始正文、Collection 变量和同步脚本会进入导入预览。文件正文、复杂认证、脚本异步能力和 Collection 继承语义会列出警告，脚本默认关闭，需逐条检查后启用。

JSON 备份仅针对当前项目，包含目录、请求脚本、脚本库和环境配置。脚本源码按原文导出，分享前请检查是否包含密钥。恢复会替换当前项目的脚本库，旧备份中没有脚本库时恢复为空库。恢复后请求的脚本执行总开关默认关闭，其他项目不受影响。
