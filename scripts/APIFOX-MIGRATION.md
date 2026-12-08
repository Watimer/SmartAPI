# 本地 Apifox 九院项目迁移

本工具执行一次性本地迁移，不自动后台同步。源数据和迁移产物不得放入仓库；使用用户 Application Support 下权限为 0700 的私有迁移目录，文件权限为 0600。

`read-apifox-snapshot.py` 从已经复制的 IndexedDB 快照读取环境数据，依赖外部 CCL Chromium Reader 与 ccl_simplesnappy；不修改正在运行的 Apifox 数据库。

`convert-jiuyuan-apifox.py <私有目录>` 读取九院项目原生导出、decoded.json 与已备份的通用设置，生成 `jiuyuan-import.json`。只支持本次已审计的项目结构，不作为通用 Apifox 导入器。重复输出会失败，避免覆盖已有迁移记录。

验证转换：`python3 -S scripts/test_apifox_conversion.py`。

在 src-tauri 目录运行：

```sh
cargo run --example import_workspace -- '<apitool数据目录>' '<迁移文件>' --check
cargo run --example import_workspace -- '<apitool数据目录>' '<迁移文件>' --apply
```

执行前须备份目标数据库并确认客户端没有正在保存项目。`--check` 只检查反序列化；`--apply` 在事务中创建新项目，调用现有存储模块的钥匙串编解码，完成回读相等性检查后提交。相同来源项目的稳定 UUID 已存在时直接拒绝，不覆盖用户数据。该工具不发送 HTTP 请求、不执行脚本、不清理响应文件。

请求用例转为带来源 ID 的独立请求，脚本默认禁用。公共脚本另存原文，已有引用展开到请求脚本。Apifox 专有处理器、Socket 和场景测试仅在源导出中归档，未实现兼容运行。
