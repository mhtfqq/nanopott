use crate::codec::{CodecId, LosslessCodec};
use crate::error::{NanopottError, Result};
use lepton_jpeg::{
    EnabledFeatures, SingleThreadPool, decode_lepton, encode_lepton, encode_lepton_verify,
};
use std::io::Cursor;

/// Pure-Rust lossless JPEG recompression powered by Microsoft's `lepton_jpeg`.
/// Supports both baseline and progressive JPEGs and restores 100% bit-exact original files
/// (including all EXIF/ICC/XMP metadata segments).
#[derive(Debug, Default, Clone)]
pub struct LeptonCodec;

impl LeptonCodec {
    pub fn new() -> Self {
        Self
    }

    fn features() -> EnabledFeatures {
        EnabledFeatures::compat_lepton_vector_write()
    }
}

impl LosslessCodec for LeptonCodec {
    fn id(&self) -> CodecId {
        CodecId::LeptonV1
    }

    fn name(&self) -> &'static str {
        "Lepton Lossless JPEG (Pure Rust)"
    }

    fn compress_jpeg(&self, jpeg_bytes: &[u8], verify_roundtrip: bool) -> Result<Vec<u8>> {
        let features = Self::features();
        // Use SingleThreadPool inside each call because NanoPott parallelizes across files via Rayon
        let pool = SingleThreadPool::default();

        if verify_roundtrip {
            let (compressed, _metrics) = encode_lepton_verify(jpeg_bytes, &features, &pool)
                .map_err(|e| NanopottError::Codec {
                    codec: "lepton_v1".into(),
                    message: e.to_string(),
                })?;
            Ok(compressed)
        } else {
            let mut reader = Cursor::new(jpeg_bytes);
            let mut out = Cursor::new(Vec::with_capacity(jpeg_bytes.len()));
            encode_lepton(&mut reader, &mut out, &features, &pool).map_err(|e| {
                NanopottError::Codec {
                    codec: "lepton_v1".into(),
                    message: e.to_string(),
                }
            })?;
            Ok(out.into_inner())
        }
    }

    fn decompress_jpeg(&self, compressed_bytes: &[u8]) -> Result<Vec<u8>> {
        let features = Self::features();
        let pool = SingleThreadPool::default();
        let mut reader = Cursor::new(compressed_bytes);
        let mut out = Vec::with_capacity(compressed_bytes.len() * 5 / 4);
        decode_lepton(&mut reader, &mut out, &features, &pool).map_err(|e| {
            NanopottError::Codec {
                codec: "lepton_v1".into(),
                message: e.to_string(),
            }
        })?;
        Ok(out)
    }
}
