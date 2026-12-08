#[path = "../src/model.rs"]
mod model;

mod store {
    include!("../src/store.rs");

    pub fn import_new(root: &Path, project: &Project, workspace: &Workspace) -> Result<(), String> {
        uuid::Uuid::parse_str(&project.id).map_err(|error| error.to_string())?;
        if project.name.trim().is_empty() || project.name.chars().count() > 80 {
            return Err("无效项目名称".into());
        }
        if workspace.version != 1 || !(1..=300).contains(&workspace.default_timeout) {
            return Err("无效工作区版本或默认超时".into());
        }
        if workspace
            .requests
            .iter()
            .any(|request| request.scripts_enabled)
        {
            return Err("迁移时必须禁用脚本".into());
        }
        let db = Connection::open_with_flags(
            root.join("apitool.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .map_err(|error| error.to_string())?;
        let store = Store {
            db: Mutex::new(db),
            cache: root.join("responses"),
        };
        let mut db = store.db.lock().map_err(|error| error.to_string())?;
        let transaction = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
                [&project.id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if exists {
            return Err("来源项目已导入，拒绝覆盖或重复导入".into());
        }
        let data = encode(workspace)?;
        let decoded: Workspace = decode(&data)?;
        if serde_json::to_value(decoded).map_err(|error| error.to_string())?
            != serde_json::to_value(workspace).map_err(|error| error.to_string())?
        {
            return Err("钥匙串编码回读校验失败".into());
        }
        transaction
            .execute(
                "INSERT INTO projects(id,name,data) VALUES(?1,?2,?3)",
                params![project.id, project.name, data],
            )
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct Import {
    project: model::Project,
    workspace: model::Workspace,
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() != 4 || !["--check", "--apply"].contains(&arguments[3].as_str()) {
        return Err("用法：import_workspace <数据目录> <迁移文件> <--check|--apply>".into());
    }
    let imports: Vec<Import> =
        serde_json::from_slice(&std::fs::read(&arguments[2]).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    if imports.len() != 1 {
        return Err("一次仅允许迁移一个项目".into());
    }
    let import = &imports[0];
    if arguments[3] == "--apply" {
        store::import_new(
            std::path::Path::new(&arguments[1]),
            &import.project,
            &import.workspace,
        )?;
    }
    println!(
        "{}: {} requests, {} environments, {} folders",
        arguments[3],
        import.workspace.requests.len(),
        import.workspace.environments.len(),
        import.workspace.folders.len()
    );
    Ok(())
}
