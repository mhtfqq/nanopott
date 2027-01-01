pub mod lepton;

use crate::error::{NanopottError, Result};
use serde::{Deserialize, Serialize};

/// Stable codec identifiers persisted inside `.npot` archive manifests.
/// Modular design lets us plug in JPEG XL lossless transcode (`JxlLosslessV1`) in the future
/// without breaking existing `.npot` archives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodecId {
    /// Original raw bytes stored verbatim (used for HEIF keepers or non-standard JPEGs)
    RawPassThrough,
    /// Microsoft pure-Rust Lepton lossless JPEG recompression (~20–23% smaller, 100% bit-exact)
    LeptonV1,
    /// Reserved slot for future ISO JPEG XL lossless JPEG transcode plugin
    JxlLosslessV1,
    /// Compact lossy JPEG proxy for rejected/burst soft-archive
    ProxyJpegV1,
}

/// Output of a lossless compression pass.
#[derive(Debug, Clone)]
pub struct CompressedBlob {
    pub codec: CodecId,
    pub data: Vec<u8>,
    pub verified_bit_exact: bool,
}

/// Modular lossless JPEG recompression trait.
pub trait LosslessCodec: Send + Sync {
    fn id(&self) -> CodecId;
    fn name(&self) -> &'static str;
    fn compress_jpeg(&self, jpeg_bytes: &[u8], verify_roundtrip: bool) -> Result<Vec<u8>>;
    fn decompress_jpeg(&self, compressed_bytes: &[u8]) -> Result<Vec<u8>>;
}

/// Compresses a keeper JPEG using the active lossless codec (`lepton_jpeg`), verifying
/// bit-exact roundtrip when requested and gracefully falling back to `RawPassThrough`
/// if the JPEG is malformed/unusual or doesn't shrink.
pub fn compress_keeper_jpeg(
    jpeg_bytes: &[u8],
    codec: &dyn LosslessCodec,
    verify_roundtrip: bool,
) -> CompressedBlob {
    match codec.compress_jpeg(jpeg_bytes, verify_roundtrip) {
        Ok(encoded) if encoded.len() < jpeg_bytes.len() => CompressedBlob {
            codec: codec.id(),
            data: encoded,
            verified_bit_exact: verify_roundtrip,
        },
        _ => CompressedBlob {
            codec: CodecId::RawPassThrough,
            data: jpeg_bytes.to_vec(),
            verified_bit_exact: true,
        },
    }
}

/// Restores exact original bytes from any `.npot` blob codec.
pub fn decompress_blob(codec: CodecId, stored_bytes: &[u8]) -> Result<Vec<u8>> {
    match codec {
        CodecId::RawPassThrough | CodecId::ProxyJpegV1 => Ok(stored_bytes.to_vec()),
        CodecId::LeptonV1 => lepton::LeptonCodec::new().decompress_jpeg(stored_bytes),
        CodecId::JxlLosslessV1 => Err(NanopottError::Codec {
            codec: "jxl_lossless_v1".into(),
            message: "JPEG XL codec plugin is not enabled in this build".into(),
        }),
    }
}
