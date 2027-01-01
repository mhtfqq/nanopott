use crate::error::Result;
use crate::files::replace_file;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Strategy used when copying a selected photo ('M' key) into the output folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyStrategy {
    /// Tier 1: Reflink (CoW on macOS APFS / Win ReFS / Linux Btrfs/XFS)
    /// Tier 2: Hardlink (0-byte instant on Windows NTFS same volume)
    /// Tier 3: Atomic full file copy (cross-volume fallback)
    #[default]
    AutoReflinkHardlinkCopy,
    /// Tier 1: Reflink (CoW)
    /// Tier 2: Full file copy (never creates hardlinks on NTFS)
    ReflinkThenCopy,
    /// Always make an independent full copy
    AlwaysCopy,
}

/// How filename collisions in the output directory are resolved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionPolicy {
    /// If destination exists and has identical BLAKE3 hash, skip; otherwise append `_2`, `_3`, etc.
    #[default]
    SkipIfIdenticalElseRename,
    /// Always pick a unique name (`photo_2.jpg`) if destination exists.
    AlwaysRename,
    /// Overwrite existing file at destination.
    Overwrite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Saved destination folder for instant 'M' reflink/copy actions.
    pub output_dir: Option<PathBuf>,
    /// Most recently opened source folder.
    pub last_source_dir: Option<PathBuf>,
    /// The latest source folders, newest first.
    pub recent_dirs: Vec<PathBuf>,
    /// Copy strategy for 'M' action.
    pub copy_strategy: CopyStrategy,
    /// Collision handling when two files share the same filename.
    pub collision_policy: CollisionPolicy,
    /// Maximum seconds between adjacent shots to group into a burst.
    pub burst_max_gap_secs: f64,
    /// Maximum perceptual dHash Hamming distance (0..64) within a burst.
    pub burst_max_dhash_distance: u32,
    /// Longest edge in pixels for lossy proxy images.
    pub proxy_max_dimension: u32,
    /// JPEG/WebP lossy quality (1..100) for proxies.
    pub proxy_quality: u8,
    /// When packing `.npot` archive, keep rejected/burst photos as tiny proxies instead of dropping them.
    pub archive_rejects_as_proxy: bool,
    /// Verify bit-exact roundtrip after lossless JPEG recompression.
    pub verify_lossless_roundtrip: bool,
    /// Include subdirectories recursively when scanning a folder.
    pub recursive_scan: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_dir: None,
            last_source_dir: None,
            recent_dirs: Vec::new(),
            copy_strategy: CopyStrategy::AutoReflinkHardlinkCopy,
            collision_policy: CollisionPolicy::SkipIfIdenticalElseRename,
            burst_max_gap_secs: 2.5,
            burst_max_dhash_distance: 16,
            proxy_max_dimension: 1440,
            proxy_quality: 70,
            archive_rejects_as_proxy: true,
            verify_lossless_roundtrip: true,
            recursive_scan: true,
        }
    }
}

const MAX_RECENT_DIRS: usize = 5;

/// `NANOPOTT_DATA_DIR` keeps settings, catalogs and previews in one chosen folder
/// (portable installs, automated tests).
fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os("NANOPOTT_DATA_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

impl AppConfig {
    pub fn default_config_path() -> Option<PathBuf> {
        if let Some(root) = data_dir_override() {
            return Some(root.join("config.json"));
        }
        ProjectDirs::from("com", "nanopott", "NanoPott")
            .map(|dirs| dirs.config_dir().join("config.json"))
    }

    pub fn default_cache_dir() -> PathBuf {
        if let Some(root) = data_dir_override() {
            return root.join("cache");
        }
        ProjectDirs::from("com", "nanopott", "NanoPott")
            .map(|dirs| dirs.cache_dir().to_path_buf())
            .unwrap_or_else(|| std::env::temp_dir().join("nanopott-cache"))
    }

    pub fn load_default() -> Self {
        Self::default_config_path()
            .and_then(|p| Self::load_from(&p).ok())
            .unwrap_or_default()
    }

    pub fn save_default(&self) -> Result<PathBuf> {
        let path =
            Self::default_config_path().unwrap_or_else(|| PathBuf::from("nanopott-config.json"));
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)?;
        let mut cfg: AppConfig = serde_json::from_str(&content)?;
        // Settings written before the list existed only know the last folder
        if cfg.recent_dirs.is_empty() {
            cfg.recent_dirs.extend(cfg.last_source_dir.clone());
        }
        Ok(cfg)
    }

    /// Puts an opened folder at the top of the recent ones.
    pub fn remember_source(&mut self, dir: &Path) {
        self.forget_source(dir);
        self.recent_dirs.insert(0, dir.to_path_buf());
        self.recent_dirs.truncate(MAX_RECENT_DIRS);
        self.last_source_dir = Some(dir.to_path_buf());
    }

    /// Takes a folder off the recent ones. The folder itself and its marks stay.
    pub fn forget_source(&mut self, dir: &Path) {
        // Windows paths may differ in upper and lower case only
        let key = |path: &Path| path.to_string_lossy().to_lowercase();
        self.recent_dirs.retain(|known| key(known) != key(dir));
        // An empty list is filled with the last folder when the settings are read
        self.last_source_dir.take_if(|last| key(last) == key(dir));
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        replace_file(path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_folders_are_unique_limited_and_newest_first() {
        let mut config = AppConfig::default();
        for name in ["a", "b", "c", "d", "e", "f", "B"] {
            config.remember_source(Path::new(name));
        }
        let expected: Vec<PathBuf> = ["B", "f", "e", "d", "c"].map(PathBuf::from).into();
        assert_eq!(config.recent_dirs, expected);
        assert_eq!(config.last_source_dir, Some(PathBuf::from("B")));
    }

    #[test]
    fn a_forgotten_folder_does_not_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut config = AppConfig::default();
        config.remember_source(Path::new("old"));
        config.remember_source(Path::new("new"));
        config.forget_source(Path::new("NEW"));
        assert_eq!(config.recent_dirs, [PathBuf::from("old")]);
        config.forget_source(Path::new("old"));
        config.save_to(&path).unwrap();
        assert!(AppConfig::load_from(&path).unwrap().recent_dirs.is_empty());
    }

    #[test]
    fn older_settings_keep_their_last_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"last_source_dir":"photos"}"#).unwrap();
        let config = AppConfig::load_from(&path).unwrap();
        assert_eq!(config.recent_dirs, [PathBuf::from("photos")]);
    }
}
