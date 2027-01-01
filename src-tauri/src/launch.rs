//! What the app was started for: normally, or by Explorer with an archive.

use serde::Serialize;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub const EXTRACT_FLAG: &str = "--extract";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "path", rename_all = "snake_case")]
pub enum LaunchRequest {
    Normal,
    OpenArchive(PathBuf),
    ExtractArchive(PathBuf),
}

impl LaunchRequest {
    /// Reads the arguments that follow the program name.
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Self {
        let mut args = args.into_iter();
        match args.next() {
            Some(flag) if flag == EXTRACT_FLAG => args
                .next()
                .map_or(Self::Normal, |path| Self::ExtractArchive(path.into())),
            Some(path) if PathBuf::from(&path).is_file() => Self::OpenArchive(path.into()),
            _ => Self::Normal,
        }
    }

    pub fn is_extract(&self) -> bool {
        matches!(self, Self::ExtractArchive(_))
    }
}

pub struct Launch {
    pub request: LaunchRequest,
    /// Closing the window has to wait until a half-filled folder is removed.
    pub extracting: AtomicBool,
}

impl Launch {
    pub fn new(request: LaunchRequest) -> Self {
        Self {
            request,
            extracting: AtomicBool::new(false),
        }
    }

    pub fn is_extracting(&self) -> bool {
        self.extracting.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> LaunchRequest {
        LaunchRequest::from_args(args.iter().map(OsString::from))
    }

    #[test]
    fn arguments_from_explorer_are_understood() {
        let file = std::env::current_exe().unwrap();
        let name = file.to_str().unwrap();
        assert_eq!(parse(&[]), LaunchRequest::Normal);
        assert_eq!(parse(&["--unknown"]), LaunchRequest::Normal);
        assert_eq!(parse(&[EXTRACT_FLAG]), LaunchRequest::Normal);
        assert_eq!(parse(&[name]), LaunchRequest::OpenArchive(file.clone()));
        assert_eq!(
            parse(&[EXTRACT_FLAG, name]),
            LaunchRequest::ExtractArchive(file)
        );
    }
}
