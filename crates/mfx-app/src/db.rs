//! Everything the app remembers between runs, except project files and secrets.
use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

pub struct Db(Mutex<Connection>);
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Db {
    pub fn open(path: Option<&Path>) -> Result<Self> {
        let c = match path {
            Some(p) => Connection::open(p)?,
            None => Connection::open_in_memory()?,
        };
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        let _ = c.pragma_update(None, "journal_mode", "WAL");
        c.execute_batch(
            "create table if not exists kv(k text primary key, v text not null);
             create table if not exists recent(path text primary key, id text, meta text not null, at integer not null);
             create table if not exists fav(kind text, id text, primary key(kind, id));
             create table if not exists preset(id text primary key, kind text not null, name text not null, data text not null, at integer not null);
             create table if not exists asset(id text primary key, name text not null, category text not null, path text not null, licence text not null, meta text not null, at integer not null);
             create table if not exists connection(id text primary key, data text not null, at integer not null);
             create table if not exists conversation(id text primary key, project text not null, title text not null, mode text not null, at integer not null);
             create table if not exists message(id integer primary key autoincrement, conv text not null, role text not null, body text not null, meta text not null, at integer not null);
             create index if not exists message_conv on message(conv, id);",
        )?;
        Ok(Db(Mutex::new(c)))
    }
    pub fn get(&self, k: &str) -> Option<Value> {
        let s: Option<String> = self.0.lock().query_row("select v from kv where k=?1", [k], |r| r.get(0)).optional().ok()?;
        serde_json::from_str(&s?).ok()
    }
    pub fn set(&self, k: &str, v: &Value) -> Result<()> {
        self.0.lock().execute("insert into kv values(?1,?2) on conflict(k) do update set v=?2", params![k, v.to_string()])?;
        Ok(())
    }

    pub fn recent_add(&self, path: &str, id: &str, meta: &Value) -> Result<()> {
        let c = self.0.lock();
        c.execute("insert into recent values(?1,?2,?3,?4) on conflict(path) do update set id=?2, meta=?3, at=?4", params![path, id, meta.to_string(), now()])?;
        c.execute("delete from recent where path not in (select path from recent order by at desc limit 60)", [])?;
        Ok(())
    }
    pub fn recents(&self) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select path, id, meta, at from recent order by at desc")?;
        let r = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?;
        Ok(r.flatten()
            .map(|(p, id, m, at)| {
                let mut v: Value = serde_json::from_str(&m).unwrap_or(json!({}));
                let f = std::fs::metadata(&p).ok();
                let modified = f.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                v["path"] = p.into();
                v["id"] = id.into();
                v["opened"] = at.into();
                v["exists"] = f.is_some().into();
                v["modified"] = modified.into();
                v
            })
            .collect())
    }
    pub fn recent_remove(&self, path: Option<&str>) -> Result<()> {
        match path {
            Some(p) => self.0.lock().execute("delete from recent where path=?1", [p])?,
            None => self.0.lock().execute("delete from recent", [])?,
        };
        Ok(())
    }

    pub fn fav(&self, kind: &str, id: &str, on: bool) -> Result<()> {
        let q = if on { "insert or ignore into fav values(?1,?2)" } else { "delete from fav where kind=?1 and id=?2" };
        self.0.lock().execute(q, [kind, id])?;
        Ok(())
    }
    pub fn favs(&self) -> Result<Value> {
        let c = self.0.lock();
        let mut q = c.prepare("select kind, id from fav")?;
        let mut o = json!({});
        for (k, id) in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.flatten() {
            if !o[&k].is_array() {
                o[&k] = json!([]);
            }
            o[&k].as_array_mut().unwrap().push(id.into());
        }
        Ok(o)
    }

    pub fn preset_save(&self, id: &str, kind: &str, name: &str, data: &Value) -> Result<()> {
        self.0.lock().execute("insert into preset values(?1,?2,?3,?4,?5) on conflict(id) do update set name=?3, data=?4, at=?5", params![id, kind, name, data.to_string(), now()])?;
        Ok(())
    }
    pub fn preset_delete(&self, id: &str) -> Result<()> {
        self.0.lock().execute("delete from preset where id=?1", [id])?;
        Ok(())
    }
    pub fn presets(&self) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select id, kind, name, data, at from preset order by at desc")?;
        let r = q.query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "data": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null), "at": r.get::<_, i64>(4)?}))
        })?;
        Ok(r.flatten().collect())
    }

    pub fn asset_add(&self, id: &str, name: &str, category: &str, path: &str, licence: &str, meta: &Value) -> Result<()> {
        self.0.lock().execute("insert or replace into asset values(?1,?2,?3,?4,?5,?6,?7)", params![id, name, category, path, licence, meta.to_string(), now()])?;
        Ok(())
    }
    /// Forget an asset and return where its file is.
    pub fn asset_remove(&self, id: &str) -> Result<Option<String>> {
        let c = self.0.lock();
        let p = c.query_row("select path from asset where id=?1", [id], |r| r.get(0)).optional()?;
        c.execute("delete from asset where id=?1", [id])?;
        Ok(p)
    }
    pub fn assets(&self) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select id, name, category, path, licence, meta from asset order by category, name")?;
        let r = q.query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "category": r.get::<_, String>(2)?, "path": r.get::<_, String>(3)?, "licence": r.get::<_, String>(4)?, "media": serde_json::from_str::<Value>(&r.get::<_, String>(5)?).unwrap_or(Value::Null)}))
        })?;
        Ok(r.flatten().collect())
    }

    pub fn connection_save(&self, id: &str, data: &Value) -> Result<()> {
        self.0.lock().execute("insert into connection values(?1,?2,?3) on conflict(id) do update set data=?2", params![id, data.to_string(), now()])?;
        Ok(())
    }
    pub fn connection_remove(&self, id: &str) -> Result<()> {
        self.0.lock().execute("delete from connection where id=?1", [id])?;
        Ok(())
    }
    pub fn connections(&self) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select data from connection order by at")?;
        let r = q.query_map([], |r| r.get::<_, String>(0))?;
        Ok(r.flatten().filter_map(|s| serde_json::from_str(&s).ok()).collect())
    }

    pub fn conversation_new(&self, id: &str, project: &str, title: &str, mode: &str) -> Result<()> {
        self.0.lock().execute("insert into conversation values(?1,?2,?3,?4,?5)", params![id, project, title, mode, now()])?;
        Ok(())
    }
    pub fn conversations(&self, project: &str) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select id, title, mode, at from conversation where project=?1 order by at desc")?;
        let r = q.query_map([project], |r| Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "mode": r.get::<_, String>(2)?, "at": r.get::<_, i64>(3)?})))?;
        Ok(r.flatten().collect())
    }
    pub fn conversation_delete(&self, id: &str) -> Result<()> {
        let c = self.0.lock();
        c.execute("delete from message where conv=?1", [id])?;
        c.execute("delete from conversation where id=?1", [id])?;
        Ok(())
    }
    pub fn message_add(&self, conv: &str, role: &str, body: &str, meta: &Value) -> Result<i64> {
        let c = self.0.lock();
        c.execute("insert into message(conv,role,body,meta,at) values(?1,?2,?3,?4,?5)", params![conv, role, body, meta.to_string(), now()])?;
        let id = c.last_insert_rowid();
        c.execute("update conversation set at=?2 where id=?1", params![conv, now()])?;
        Ok(id)
    }
    pub fn message_get(&self, id: i64) -> Result<Option<Value>> {
        let m: Option<String> = self.0.lock().query_row("select meta from message where id=?1", [id], |r| r.get(0)).optional()?;
        Ok(m.and_then(|m| serde_json::from_str(&m).ok()))
    }
    pub fn message_meta(&self, id: i64, meta: &Value) -> Result<()> {
        self.0.lock().execute("update message set meta=?2 where id=?1", params![id, meta.to_string()])?;
        Ok(())
    }
    pub fn messages(&self, conv: &str) -> Result<Vec<Value>> {
        let c = self.0.lock();
        let mut q = c.prepare("select id, role, body, meta, at from message where conv=?1 order by id")?;
        let r = q.query_map([conv], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "role": r.get::<_, String>(1)?, "text": r.get::<_, String>(2)?, "meta": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null), "at": r.get::<_, i64>(4)?})))?;
        Ok(r.flatten().collect())
    }
}
