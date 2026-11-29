//! Bounded, best-effort activity diagnostic shared by cooperating processes.
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};

const LIMIT: u64 = 10 * 1024 * 1024;

pub fn append(file: &mut File, line: &[u8]) -> io::Result<()> {
    if line.len() as u64 > LIMIT {
        return Ok(());
    }
    // Nonblocking: diagnostics must never hold up activity reporting. Every
    // writer locks the same file, including while it checks size and clears it.
    file.try_lock()?;
    let result = (|| {
        if file.metadata()?.len().saturating_add(line.len() as u64) > LIMIT {
            file.set_len(0)?;
        }
        file.seek(SeekFrom::End(0))?;
        file.write_all(line)
    })();
    let unlock = file.unlock();
    result.and(unlock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    fn path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pullcept-probe-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
    }

    #[test]
    fn clears_oversized_file_and_preserves_complete_new_line() {
        let path = path();
        let mut file = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        file.set_len(LIMIT + 1).unwrap();
        append(&mut file, b"new line\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new line\n");
        drop(file);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn worker() {
        let Ok(path) = std::env::var("PULLCEPT_TEST_PROBE_PATH") else { return };
        let mut file = OpenOptions::new().write(true).open(path).unwrap();
        for _ in 0..2000 {
            let _ = append(&mut file, b"complete line\n");
        }
    }

    #[test]
    fn concurrent_processes_keep_complete_lines_and_bound() {
        let path = path();
        let file = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        file.set_len(LIMIT + 1).unwrap();
        drop(file);
        let mut children: Vec<_> = (0..4).map(|_| std::process::Command::new(std::env::current_exe().unwrap())
            .arg("tests::worker")
            .env("PULLCEPT_TEST_PROBE_PATH", &path).spawn().unwrap()).collect();
        for child in &mut children { assert!(child.wait().unwrap().success()); }
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() as u64 <= LIMIT && !bytes.is_empty());
        assert!(bytes.chunks_exact(b"complete line\n".len()).all(|line| line == b"complete line\n"));
        assert_eq!(bytes.len() % b"complete line\n".len(), 0);
        std::fs::remove_file(path).unwrap();
    }
}
