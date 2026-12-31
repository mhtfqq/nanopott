use crate::error::Result;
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
        let cfg: AppConfig = serde_json::from_str(&content)?;
        Ok(cfg)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
}
