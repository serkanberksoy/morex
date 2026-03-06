use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum Source {
    File(PathBuf),
    Stdin,
}

#[derive(Debug, Clone)]
pub struct Buffer {
    pub lines: Vec<String>,
    pub source: Source,
}

impl Buffer {
    pub fn name(&self) -> String {
        match &self.source {
            Source::File(p) => p.display().to_string(),
            Source::Stdin => "<stdin>".to_string(),
        }
    }
}

/// Collapse consecutive blank lines into a single blank line.
pub fn squeeze(lines: Vec<String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::with_capacity(lines.len());
    let mut last_blank = false;
    for line in lines {
        let is_blank = line.trim().is_empty();
        if is_blank && last_blank {
            continue;
        }
        last_blank = is_blank;
        result.push(line);
    }
    result
}

pub fn load_file(path: &Path) -> Result<Buffer, io::Error> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let lines: Result<Vec<String>, io::Error> = reader.lines().collect();
    Ok(Buffer {
        lines: lines?,
        source: Source::File(path.to_path_buf()),
    })
}

pub fn load_stdin() -> Result<Buffer, io::Error> {
    let stdin = io::stdin();
    let mut content = String::new();
    stdin.lock().read_to_string(&mut content)?;
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    Ok(Buffer {
        lines,
        source: Source::Stdin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_squeeze_removes_consecutive_blanks() {
        let lines = vec![
            "hello".to_string(),
            "".to_string(),
            "".to_string(),
            "world".to_string(),
            "".to_string(),
        ];
        let result = squeeze(lines);
        assert_eq!(result, vec!["hello", "", "world", ""]);
    }

    #[test]
    fn test_squeeze_no_consecutive_blanks() {
        let lines = vec!["a".to_string(), "".to_string(), "b".to_string()];
        let result = squeeze(lines.clone());
        assert_eq!(result, lines);
    }

    #[test]
    fn test_squeeze_all_blank() {
        let lines = vec!["".to_string(), "".to_string(), "".to_string()];
        let result = squeeze(lines);
        assert_eq!(result, vec![""]);
    }

    #[test]
    fn test_squeeze_empty_input() {
        let lines: Vec<String> = vec![];
        let result = squeeze(lines);
        assert!(result.is_empty());
    }

    #[test]
    fn test_load_file_nonexistent() {
        let result = load_file(Path::new("/nonexistent/path/file.txt"));
        assert!(result.is_err());
    }

    #[test]
    fn test_buffer_name_stdin() {
        let buf = Buffer {
            lines: vec![],
            source: Source::Stdin,
        };
        assert_eq!(buf.name(), "<stdin>");
    }

    #[test]
    fn test_buffer_name_file() {
        let buf = Buffer {
            lines: vec![],
            source: Source::File(PathBuf::from("/tmp/test.txt")),
        };
        assert_eq!(buf.name(), "/tmp/test.txt");
    }
}
