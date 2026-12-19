use crate::model::{visit_secrets, ApiRequest, Draft, HistoryEntry, Project, Workspace};
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Store {
    pub db: Mutex<Connection>,
    pub cache: PathBuf,
}

impl Store {
    pub fn check_response(&self, project_id: &str, id: &str) -> Result<(), String> {
        uuid::Uuid::parse_str(id).map_err(|_| "无效响应标识")?;
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM history WHERE project_id=?1 AND id=?2)",
                params![project_id, id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            return Err("当前项目中没有此响应，可能已被清理".into());
        }
        Ok(())
    }
    pub fn open(root: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(root.join("responses")).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))
                .map_err(|error| error.to_string())?;
        }
        let mut db =
            Connection::open(root.join("apitool.sqlite")).map_err(|error| error.to_string())?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS workspace (id INTEGER PRIMARY KEY CHECK(id=1), data TEXT NOT NULL); CREATE TABLE IF NOT EXISTS history (id TEXT PRIMARY KEY, created INTEGER NOT NULL, data TEXT NOT NULL, size INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS drafts (project_id TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL, PRIMARY KEY(project_id, id));") .map_err(|error| error.to_string())?;
        let version: u32 = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if version == 0 {
            let backup = root.join("before-projects.sqlite");
            if !backup.exists() {
                db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
                    .map_err(|error| format!("迁移前备份失败：{error}"))?;
            }
            let transaction = db.transaction().map_err(|error| error.to_string())?;
            transaction.execute_batch("CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, data TEXT); INSERT INTO projects VALUES('default','默认项目', (SELECT data FROM workspace WHERE id=1)); ALTER TABLE history ADD COLUMN project_id TEXT NOT NULL DEFAULT 'default'; CREATE INDEX history_project ON history(project_id, created DESC); PRAGMA user_version=1;").map_err(|error| format!("项目迁移失败（已回滚）：{error}"))?;
            transaction.commit().map_err(|error| error.to_string())?;
        } else if version != 1 {
            return Err("数据库版本高于当前客户端支持版本".into());
        }
        let store = Self {
            db: Mutex::new(db),
            cache: root.join("responses"),
        };
        let db = store.db.lock().map_err(|error| error.to_string())?;
        for entry in std::fs::read_dir(&store.cache).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let exists: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM history WHERE id=?1)",
                    [entry.file_name().to_string_lossy().as_ref()],
                    |row| row.get(0),
                )
                .map_err(|error| error.to_string())?;
            if !exists {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        drop(db);
        Ok(store)
    }

    pub fn projects(&self) -> Result<Vec<Project>, String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let mut stmt = db
            .prepare("SELECT id,name FROM projects ORDER BY rowid")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn edit_project(&self, project: &Project, create: bool) -> Result<(), String> {
        let name = project.name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("项目名称须为 1–80 个字符".into());
        }
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let changed = if create {
            uuid::Uuid::parse_str(&project.id).map_err(|_| "无效项目标识")?;
            db.execute(
                "INSERT INTO projects(id,name) VALUES(?1,?2)",
                params![project.id, name],
            )
        } else {
            db.execute(
                "UPDATE projects SET name=?2 WHERE id=?1",
                params![project.id, name],
            )
        }
        .map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("项目不存在".into());
        }
        Ok(())
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        let mut db = self.db.lock().map_err(|error| error.to_string())?;
        let transaction = db.transaction().map_err(|error| error.to_string())?;
        let count: u32 = transaction
            .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if count <= 1 {
            return Err("至少保留一个项目".into());
        }
        let ids = {
            let mut statement = transaction
                .prepare("SELECT id FROM history WHERE project_id=?1")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([project_id], |row| row.get::<_, String>(0))
                .map_err(|error| error.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?
        };
        let removed = transaction
            .execute("DELETE FROM projects WHERE id=?1", [project_id])
            .map_err(|error| error.to_string())?;
        if removed != 1 {
            return Err("项目不存在".into());
        }
        transaction
            .execute("DELETE FROM history WHERE project_id=?1", [project_id])
            .map_err(|error| error.to_string())?;
        transaction
            .execute("DELETE FROM drafts WHERE project_id=?1", [project_id])
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
        for id in ids {
            if uuid::Uuid::parse_str(&id).is_ok() {
                let _ = std::fs::remove_file(self.cache.join(id));
            }
        }
        Ok(())
    }

    pub fn load(&self, project_id: &str) -> Result<Option<Workspace>, String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let mut stmt = db
            .prepare("SELECT data FROM projects WHERE id=?1")
            .map_err(|error| error.to_string())?;
        let mut rows = stmt
            .query([project_id])
            .map_err(|error| error.to_string())?;
        match rows.next().map_err(|error| error.to_string())? {
            Some(row) => row
                .get::<_, Option<String>>(0)
                .map_err(|error| error.to_string())?
                .map(|data| decode(&data))
                .transpose(),
            None => Err("项目不存在".into()),
        }
    }

    pub fn save(&self, project_id: &str, workspace: &Workspace) -> Result<(), String> {
        if workspace.version != 1 {
            return Err("不支持的工作区版本".into());
        }
        if !(1..=300).contains(&workspace.default_timeout) {
            return Err("项目默认超时须为 1–300 秒".into());
        }
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let data = encode(workspace)?;
        let changed = db
            .execute(
                "UPDATE projects SET data=?2 WHERE id=?1",
                params![project_id, data],
            )
            .map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("项目不存在".into());
        }
        Ok(())
    }

    pub fn save_draft(&self, project_id: &str, request: &ApiRequest) -> Result<(), String> {
        uuid::Uuid::parse_str(&request.id).map_err(|_| "无效草稿标识")?;
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            return Err("项目不存在".into());
        }
        let updated = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        db.execute(
            "INSERT INTO drafts(project_id,id,data,updated) VALUES(?1,?2,?3,?4) ON CONFLICT(project_id,id) DO UPDATE SET data=excluded.data,updated=excluded.updated",
            params![project_id, request.id, encode(request)?, updated],
        )
        .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn drafts(&self, project_id: &str) -> Result<Vec<Draft>, String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let mut stmt = db
            .prepare("SELECT id,data FROM drafts WHERE project_id=?1 ORDER BY updated ASC")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        rows.map(|row| {
            let (id, data) = row.map_err(|error| error.to_string())?;
            Ok(Draft {
                id,
                request: decode(&data)?,
            })
        })
        .collect()
    }

    pub fn delete_draft(&self, project_id: &str, id: &str) -> Result<(), String> {
        uuid::Uuid::parse_str(id).map_err(|_| "无效草稿标识")?;
        let db = self.db.lock().map_err(|error| error.to_string())?;
        db.execute(
            "DELETE FROM drafts WHERE project_id=?1 AND id=?2",
            params![project_id, id],
        )
        .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn add_history(&self, project_id: &str, history: &HistoryEntry) -> Result<(), String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        db.execute(
            "INSERT INTO history(id,created,data,size,project_id) VALUES(?1,?2,?3,?4,?5)",
            params![
                history.id,
                history.created.parse::<u64>().unwrap_or(0),
                encode(history)?,
                history.response.size,
                project_id
            ],
        )
        .map_err(|error| error.to_string())?;
        let mut stmt = db
            .prepare("SELECT id,size FROM history ORDER BY created DESC,rowid DESC")
            .map_err(|error| error.to_string())?;
        let entries = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let mut total = 0;
        for (index, (id, size)) in entries.iter().enumerate() {
            total += size;
            if index >= 200 || total > 500 * 1024 * 1024 {
                db.execute("DELETE FROM history WHERE id=?1", [id])
                    .map_err(|error| error.to_string())?;
                let _ = std::fs::remove_file(self.cache.join(id));
            }
        }
        Ok(())
    }

    pub fn history(&self, project_id: &str, offset: u32) -> Result<Vec<HistoryEntry>, String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        let mut stmt = db
            .prepare("SELECT data FROM history WHERE project_id=?1 ORDER BY created DESC,rowid DESC LIMIT 30 OFFSET ?2")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![project_id, offset], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?;
        rows.map(|row| decode(&row.map_err(|error| error.to_string())?))
            .collect()
    }

    pub fn delete_history(&self, project_id: &str, id: Option<String>) -> Result<(), String> {
        let db = self.db.lock().map_err(|error| error.to_string())?;
        if let Some(id) = id {
            uuid::Uuid::parse_str(&id).map_err(|_| "无效的历史标识")?;
            let removed = db
                .execute(
                    "DELETE FROM history WHERE id=?1 AND project_id=?2",
                    params![id, project_id],
                )
                .map_err(|error| error.to_string())?;
            if removed == 1 {
                let _ = std::fs::remove_file(self.cache.join(id));
            }
        } else {
            let mut stmt = db
                .prepare("SELECT id FROM history WHERE project_id=?1")
                .map_err(|error| error.to_string())?;
            let ids = stmt
                .query_map([project_id], |row| row.get::<_, String>(0))
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            db.execute("DELETE FROM history WHERE project_id=?1", [project_id])
                .map_err(|error| error.to_string())?;
            for id in ids {
                let _ = std::fs::remove_file(self.cache.join(id));
            }
        }
        Ok(())
    }
}

fn vault() -> Result<(keyring::Entry, HashMap<String, String>), String> {
    let entry = keyring::Entry::new("dev.apitool.desktop", "credentials-v1")
        .map_err(|error| error.to_string())?;
    let data = match entry.get_password() {
        Ok(data) => {
            serde_json::from_str(&data).map_err(|error| format!("钥匙串数据损坏：{error}"))?
        }
        Err(keyring::Error::NoEntry) => HashMap::new(),
        Err(error) => return Err(format!("无法读取钥匙串：{error}")),
    };
    Ok((entry, data))
}

fn encode(value: &impl Serialize) -> Result<String, String> {
    let mut data = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let mut secrets = Vec::new();
    visit_secrets(&mut data, &mut |text| {
        if !text.is_empty() {
            secrets.push(text.clone());
        }
        Ok(())
    })?;
    if !secrets.is_empty() {
        let (entry, mut values) = vault()?;
        visit_secrets(&mut data, &mut |text| {
            if !text.is_empty() {
                let id = values
                    .iter()
                    .find(|(_, value)| *value == text)
                    .map(|(id, _)| id.clone())
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                values.insert(id.clone(), text.clone());
                *text = format!("keychain:{id}");
            }
            Ok(())
        })?;
        entry
            .set_password(&serde_json::to_string(&values).map_err(|error| error.to_string())?)
            .map_err(|error| format!("无法保存到钥匙串：{error}"))?;
    }
    serde_json::to_string(&data).map_err(|error| error.to_string())
}

fn decode<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let mut data = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let mut loaded = None;
    visit_secrets(&mut data, &mut |value| {
        if let Some(id) = value.strip_prefix("keychain:") {
            if loaded.is_none() {
                loaded = Some(vault()?.1);
            }
            *value = loaded
                .as_ref()
                .and_then(|values| values.get(id))
                .cloned()
                .ok_or("钥匙串中的凭证已丢失，请重新填写")?;
        }
        Ok(())
    })?;
    serde_json::from_value(data).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_backs_up_and_preserves_opaque_keychain_references() {
        let root = tempfile::tempdir().unwrap();
        let db = Connection::open(root.path().join("apitool.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE workspace(id INTEGER PRIMARY KEY, data TEXT NOT NULL); CREATE TABLE history(id TEXT PRIMARY KEY, created INTEGER NOT NULL, data TEXT NOT NULL, size INTEGER NOT NULL);").unwrap();
        let original = r#"{"version":1,"credentials":"keychain:unchanged"}"#;
        db.execute("INSERT INTO workspace VALUES(1, ?1)", [original])
            .unwrap();
        db.execute("INSERT INTO history VALUES('old',1,'{}',0)", [])
            .unwrap();
        drop(db);
        let store = Store::open(root.path()).unwrap();
        assert!(root.path().join("before-projects.sqlite").exists());
        let db = store.db.lock().unwrap();
        assert_eq!(
            db.query_row("SELECT data FROM projects WHERE id='default'", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
            original
        );
        assert_eq!(
            db.query_row("SELECT project_id FROM history", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "default"
        );
        drop(db);
        drop(store);
        assert_eq!(
            Store::open(root.path()).unwrap().projects().unwrap().len(),
            1
        );
        let backup = Connection::open(root.path().join("before-projects.sqlite")).unwrap();
        assert_eq!(
            backup
                .query_row("SELECT data FROM workspace", [], |row| row
                    .get::<_, String>(0))
                .unwrap(),
            original
        );
        assert_eq!(
            backup
                .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
                .unwrap(),
            0
        );
    }

    #[test]
    fn failed_migration_rolls_back_without_touching_legacy_data() {
        let root = tempfile::tempdir().unwrap();
        let db = Connection::open(root.path().join("apitool.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE workspace(id INTEGER PRIMARY KEY, data TEXT NOT NULL); INSERT INTO workspace VALUES(1, 'original'); CREATE TABLE history(id TEXT PRIMARY KEY, created INTEGER NOT NULL, data TEXT NOT NULL, size INTEGER NOT NULL, project_id TEXT);").unwrap();
        drop(db);
        assert!(Store::open(root.path()).is_err());
        let db = Connection::open(root.path().join("apitool.sqlite")).unwrap();
        assert_eq!(
            db.query_row("SELECT data FROM workspace", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "original"
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name='projects'",
                [],
                |row| row.get::<_, u32>(0)
            )
            .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
                .unwrap(),
            0
        );
        assert!(root.path().join("before-projects.sqlite").exists());
    }

    #[test]
    fn project_data_and_history_deletion_are_isolated() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::open(root.path()).unwrap();
        let project = Project {
            id: uuid::Uuid::new_v4().to_string(),
            name: "second".into(),
        };
        store.edit_project(&project, true).unwrap();
        let mut workspace: Workspace = serde_json::from_value(serde_json::json!({"version":1,"folders":[],"requests":[],"globals":[],"environments":[],"activeEnvironment":""})).unwrap();
        store.save("default", &workspace).unwrap();
        workspace.folders.push("only-second".into());
        workspace.script_library.push(crate::model::LibraryScript {
            id: "template".into(),
            name: "脚本".into(),
            source: "console.log(1)".into(),
        });
        store.save(&project.id, &workspace).unwrap();
        let first = store.load("default").unwrap().unwrap();
        let second = store.load(&project.id).unwrap().unwrap();
        assert!(first.script_library.is_empty());
        assert_eq!(second.script_library, workspace.script_library);
        assert!(first.folders.is_empty());
        assert_eq!(second.folders, vec!["only-second"]);
        assert!(store.load("missing").is_err());
        let id = uuid::Uuid::new_v4().to_string();
        store.db.lock().unwrap().execute("INSERT INTO history(id,created,data,size,project_id) VALUES(?1,1,'{}',1,'default')", [&id]).unwrap();
        std::fs::write(store.cache.join(&id), "x").unwrap();
        assert!(store.check_response("default", &id).is_ok());
        assert!(store.check_response(&project.id, &id).is_err());
        assert!(store.history(&project.id, 0).unwrap().is_empty());
        store.delete_history(&project.id, Some(id.clone())).unwrap();
        store.delete_history(&project.id, None).unwrap();
        assert!(store.cache.join(id).exists());
        store.delete_history("default", None).unwrap();
        assert_eq!(std::fs::read_dir(&store.cache).unwrap().count(), 0);
    }

    #[test]
    fn drafts_are_isolated_and_survive_reopen() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::open(root.path()).unwrap();
        let request: ApiRequest = serde_json::from_value(serde_json::json!({
            "id":"11111111-1111-4111-8111-111111111111","name":"草稿","folder":"default-folder","method":"POST","url":"http://localhost","description":"","query":[],"headers":[],"bodyKind":"json","body":"{\"draft\":true}","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"","value":"","location":"header"},"timeout":30,"redirects":true
        })).unwrap();
        store.save_draft("default", &request).unwrap();
        assert_eq!(store.drafts("default").unwrap()[0].request.body, "{\"draft\":true}");
        assert!(store.drafts("missing").unwrap().is_empty());
        drop(store);
        let reopened = Store::open(root.path()).unwrap();
        assert_eq!(reopened.drafts("default").unwrap()[0].id, request.id);
        reopened.delete_draft("default", &request.id).unwrap();
        assert!(reopened.drafts("default").unwrap().is_empty());
    }
    #[test]
    fn project_deletion_preserves_other_projects_and_rejects_last_project() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::open(root.path()).unwrap();
        let project = Project {
            id: uuid::Uuid::new_v4().to_string(),
            name: "retained".into(),
        };
        store.edit_project(&project, true).unwrap();
        let removed_history = uuid::Uuid::new_v4().to_string();
        let retained_history = uuid::Uuid::new_v4().to_string();
        for (id, owner) in [
            (&removed_history, "default"),
            (&retained_history, project.id.as_str()),
        ] {
            store
                .db
                .lock()
                .unwrap()
                .execute(
                    "INSERT INTO history(id,created,data,size,project_id) VALUES(?1,1,'{}',1,?2)",
                    params![id, owner],
                )
                .unwrap();
            std::fs::write(store.cache.join(id), "response").unwrap();
        }
        assert!(store.delete_project("missing").is_err());
        store.delete_project("default").unwrap();
        assert!(store.load("default").is_err());
        assert!(!store.cache.join(&removed_history).exists());
        assert!(store.cache.join(&retained_history).exists());
        assert!(store.check_response(&project.id, &retained_history).is_ok());
        assert_eq!(store.projects().unwrap().len(), 1);
        assert!(store
            .delete_project(&project.id)
            .unwrap_err()
            .contains("至少保留"));
        drop(store);
        let reopened = Store::open(root.path()).unwrap();
        assert_eq!(reopened.projects().unwrap()[0].id, project.id);
        assert!(reopened
            .check_response(&project.id, &retained_history)
            .is_ok());
    }

    #[test]
    fn failed_project_deletion_rolls_back_project_and_history() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::open(root.path()).unwrap();
        store
            .edit_project(
                &Project {
                    id: uuid::Uuid::new_v4().to_string(),
                    name: "other".into(),
                },
                true,
            )
            .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        store.db.lock().unwrap().execute("INSERT INTO history(id,created,data,size,project_id) VALUES(?1,1,'{}',1,'default')", [&id]).unwrap();
        std::fs::write(store.cache.join(&id), "response").unwrap();
        store.db.lock().unwrap().execute_batch("CREATE TRIGGER prevent_history_delete BEFORE DELETE ON history BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;").unwrap();
        assert!(store.delete_project("default").is_err());
        assert_eq!(store.projects().unwrap().len(), 2);
        assert!(store.load("default").is_ok());
        assert!(store.check_response("default", &id).is_ok());
        assert!(store.cache.join(id).exists());
    }

    #[test]
    fn workspace_survives_reopen() {
        let root = tempfile::tempdir().unwrap();
        let workspace = Workspace {
            version: 1,
            folders: vec!["test".into()],
            folder_names: HashMap::new(),
            folder_parents: HashMap::new(),
            script_library: vec![crate::model::LibraryScript {
                id: "test".into(),
                name: "测试脚本".into(),
                source: "console.log('test')".into(),
            }],
            requests: vec![serde_json::from_value(serde_json::json!({
                "id":"scripts","name":"scripts","folder":"test","method":"GET","url":"http://localhost","description":"","query":[],"headers":[],"bodyKind":"none","body":"","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"","value":"","location":"header"},"timeout":30,"redirects":true,"scriptsEnabled":true,
                "preScripts":[{"id":"first","name":"first","source":"api.variables.set('ready', 'yes');","enabled":true,"kind":"javascript"},{"id":"second","name":"second","source":"throw 1;","enabled":false,"kind":"javascript"}],"postScripts":[]
            })).unwrap()],
            globals: vec![],
            environments: vec![],
            active_environment: "".into(),
            default_timeout: 30,
            default_redirects: true,
        };
        Store::open(root.path())
            .unwrap()
            .save("default", &workspace)
            .unwrap();
        let reloaded = Store::open(root.path())
            .unwrap()
            .load("default")
            .unwrap()
            .unwrap();
        assert_eq!(reloaded.script_library, workspace.script_library);
        assert_eq!(
            serde_json::to_value(&reloaded.requests).unwrap(),
            serde_json::to_value(&workspace.requests).unwrap()
        );
        assert_eq!(
            Store::open(root.path())
                .unwrap()
                .load("default")
                .unwrap()
                .unwrap()
                .folders,
            vec!["test"]
        );
    }

    #[test]
    fn history_bounds_and_cleanup_preserve_recent_entries() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::open(root.path()).unwrap();
        let mut last_id = String::new();
        for number in 0..202 {
            let id = uuid::Uuid::new_v4().to_string();
            let entry: HistoryEntry = serde_json::from_value(serde_json::json!({
                "id":id,"created":number.to_string(),
                "request":{"id":"test","name":"test","folder":"test","method":"GET","url":"http://localhost","description":"","query":[],"headers":[],"bodyKind":"none","body":"","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"","value":"","location":"header"},"timeout":30,"redirects":true},
                "response":{"id":id,"status":200,"elapsed":1,"size":1,"headers":[],"preview":"","truncated":false,"binary":false}
            })).unwrap();
            std::fs::write(store.cache.join(&id), "x").unwrap();
            store.add_history("default", &entry).unwrap();
            last_id = id;
        }
        assert_eq!(store.history("default", 0).unwrap().len(), 30);
        assert_eq!(store.history("default", 180).unwrap().len(), 20);
        assert_eq!(std::fs::read_dir(&store.cache).unwrap().count(), 200);
        assert_eq!(store.history("default", 0).unwrap()[0].id, last_id);
        store
            .delete_history("default", Some(last_id.clone()))
            .unwrap();
        assert!(!store.cache.join(last_id).exists());
        std::fs::write(store.cache.join("orphan"), "partial").unwrap();
        drop(store);
        let reopened = Store::open(root.path()).unwrap();
        assert!(!reopened.cache.join("orphan").exists());
        reopened.delete_history("default", None).unwrap();
        assert_eq!(std::fs::read_dir(&reopened.cache).unwrap().count(), 0);
    }
}
