//! Strict, atomic per-topic work journals. Malformed files are never reset implicitly.
use serde_json::Value;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub fn path(dir: &Path, topic: &str) -> Result<PathBuf, String> {
    if !super::names_one_file(topic) {
        return Err("Invalid topic id".into());
    }
    Ok(dir.join("work-status").join(format!("{topic}.json")))
}
pub fn read(dir: &Path, topic: &str) -> Result<Value, String> {
    match std::fs::read(path(dir, topic)?) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid work journal: {e}"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(serde_json::json!({"records":{},"receipts":{}}))
        }
        Err(e) => Err(e.to_string()),
    }
}
pub fn save(dir: &Path, topic: &str, value: &Value) -> Result<(), String> {
    let path = path(dir, topic)?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let temp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    std::fs::rename(temp, path).map_err(|e| e.to_string())
}
/// An ID must be unique in this topic's persisted log and carry delivery-time admin evidence.
/// A log with any record that could not be read is not evidence (#687 keeps this strict:
/// a `.jsonl` line that did not parse when it was carried in still refuses).
pub fn message(dir: &Path, topic: &str, id: &str) -> Result<super::LoggedPost, String> {
    path(dir, topic)?;
    let (posts, skipped) = super::read_posts(dir, topic)?;
    if skipped > 0 {
        return Err(format!("Invalid topic log: {skipped} unreadable records"));
    }
    let mut found = None;
    for post in posts {
        if post.message_id == id {
            if found.is_some() {
                return Err("Ambiguous message id".into());
            }
            found = Some(post);
        }
    }
    found.ok_or_else(|| "No unique message in this topic".into())
}
pub fn human_answer(dir: &Path, topic: &str, id: &str) -> Result<Value, String> {
    let post = message(dir, topic, id)?;
    if post.role.as_deref() != Some("admin") {
        return Err("No verified human message in this topic".into());
    }
    Ok(
        serde_json::json!({"message_id":post.message_id,"content":post.content,"account":post.account,"name":post.speaker,"answered_at":post.ts}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_cross_topic_duplicate_and_malformed_evidence_fail() {
        let dir = std::env::temp_dir().join(format!("work-evidence-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = serde_json::json!({"message_id":"m","speaker":"human","content":"yes","ts":"now"});
        let post = |value: &Value| serde_json::from_value::<super::super::LoggedPost>(value.clone()).unwrap();
        super::super::append(&dir, "plain", &post(&p)).unwrap();
        assert!(human_answer(&dir, "plain", "m").is_err());
        let mut p = p;
        p["role"] = "admin".into();
        super::super::append(&dir, "t", &post(&p)).unwrap();
        assert_eq!(human_answer(&dir, "t", "m").unwrap()["content"], "yes");
        assert!(human_answer(&dir, "other", "m").is_err());
        super::super::append(&dir, "twice", &post(&p)).unwrap();
        super::super::append(&dir, "twice", &post(&p)).unwrap();
        assert!(human_answer(&dir, "twice", "m").is_err());
        // A line of the old log that did not parse when it was carried in.
        std::fs::write(super::super::legacy_topic_path(&dir, "torn"), format!("{p}
broken
")).unwrap();
        assert!(human_answer(&dir, "torn", "m").is_err());
        save(&dir, "t", &serde_json::json!({"records":{}})).unwrap();
        assert!(read(&dir, "t").is_ok());
        std::fs::write(path(&dir, "t").unwrap(), "broken").unwrap();
        assert!(read(&dir, "t").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// work-status R-1: a save replaces the journal through a synced temporary
    /// file renamed over it, and a save that fails returns no success and
    /// leaves the journal it was replacing as it was.
    #[test]
    fn a_save_replaces_the_journal_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("work-save-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = serde_json::json!({"records":{},"receipts":{},"n":1});
        let second = serde_json::json!({"records":{},"receipts":{},"n":2});
        save(&dir, "t", &first).unwrap();
        save(&dir, "t", &second).unwrap();
        assert_eq!(read(&dir, "t").unwrap(), second);
        let journal = path(&dir, "t").unwrap();
        let names: Vec<_> = std::fs::read_dir(journal.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("t.json")], "no temporary file is left");
        // The temporary file cannot be made: the save fails, and the journal
        // still holds the last version that was saved.
        let before = std::fs::read(&journal).unwrap();
        std::fs::create_dir(journal.with_extension("tmp")).unwrap();
        assert!(save(&dir, "t", &first).is_err());
        assert_eq!(std::fs::read(&journal).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn topic_delete_takes_only_its_work_journal() {
        let dir = std::env::temp_dir().join(format!("work-delete-{}",uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let value=serde_json::json!({"records":{},"receipts":{}});
        save(&dir,"gone",&value).unwrap(); save(&dir,"kept",&value).unwrap();
        let mut index=super::super::TopicIndex::default();
        index.realize("gone","now"); index.realize("kept","now");
        super::super::delete(&dir,&mut index,"gone").unwrap();
        assert!(!path(&dir,"gone").unwrap().exists());
        assert!(path(&dir,"kept").unwrap().exists());
        assert!(index.find("kept").is_some());
        assert!(path(&dir,"../escape").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
