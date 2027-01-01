//! The `npimg://` protocol: streams thumbnails, previews and archive entries to the UI.

use crate::state::SharedState;
use nanopott_core::{NanopottError, PhotoFormat, PreviewSize, full_size_jpeg, read_entry_bytes};
use std::panic::{AssertUnwindSafe, catch_unwind};
use tauri::http::{Response, StatusCode, header};

/// Photo ids change with the file, so an id always means the same picture.
const CACHE_FOREVER: &str = "public, max-age=31536000, immutable";
/// Archive entries are numbered from zero in every archive.
const NO_CACHE: &str = "no-store";

struct ImageError(StatusCode, String);

impl From<NanopottError> for ImageError {
    fn from(err: NanopottError) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, err.to_string())
    }
}

pub fn not_allowed() -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = StatusCode::FORBIDDEN;
    response
}

/// Answers every request, even when a damaged photo makes a decoder panic.
pub fn serve(state: &SharedState, uri_path: &str) -> Response<Vec<u8>> {
    let image = catch_unwind(AssertUnwindSafe(|| load(state, uri_path))).unwrap_or_else(|_| {
        Err(ImageError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The image decoder failed on this photo".into(),
        ))
    });
    let (status, content_type, cache, body) = match image {
        Ok((bytes, cache)) => (StatusCode::OK, "image/jpeg", cache, bytes),
        Err(ImageError(status, message)) => (
            status,
            "text/plain; charset=utf-8",
            NO_CACHE,
            message.into_bytes(),
        ),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache)
        .body(body)
        .expect("static headers are valid")
}

fn load(state: &SharedState, uri_path: &str) -> Result<(Vec<u8>, &'static str), ImageError> {
    let bad_request = || ImageError(StatusCode::BAD_REQUEST, "Invalid image address".into());
    let not_found = |what: &str| ImageError(StatusCode::NOT_FOUND, format!("{what} not found"));

    let (mode, id) = uri_path
        .trim_start_matches('/')
        .split_once('/')
        .ok_or_else(bad_request)?;
    let id: u64 = id.parse().map_err(|_| bad_request())?;

    if mode == "archive-entry" {
        let archive = state.session().active_archive_path.clone();
        let archive = archive.ok_or_else(|| not_found("Open archive"))?;
        let manifest = state.archives.manifest(&archive)?;
        let entry = manifest.entry(id as usize)?;
        let bytes = read_entry_bytes(&archive, entry)?;
        let is_jpeg = bytes.starts_with(&[0xFF, 0xD8]);
        let jpeg = if is_jpeg {
            bytes
        } else {
            full_size_jpeg(&bytes, entry.format, 1)?
        };
        return Ok((jpeg, NO_CACHE));
    }

    let photo = state.session().photo(id).cloned();
    let photo = photo.ok_or_else(|| not_found("Photo"))?;
    let bytes = match mode {
        "thumb" => state
            .previews
            .get_or_generate(&photo, PreviewSize::Thumbnail)?,
        "preview" => state
            .previews
            .get_or_generate(&photo, PreviewSize::Viewer)?,
        "full" => {
            let bytes = std::fs::read(&photo.path).map_err(NanopottError::from)?;
            if photo.format == PhotoFormat::Jpeg && photo.orientation == 1 {
                bytes
            } else {
                full_size_jpeg(&bytes, photo.format, photo.orientation)?
            }
        }
        _ => return Err(bad_request()),
    };
    Ok((bytes, CACHE_FOREVER))
}
