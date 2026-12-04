//! The icon of a scene, from the address that the library gives. The cache
//! keeps each icon beside the libraries, so an icon shows with no network.

use std::path::PathBuf;

use super::{Error, cache};

/// The address of the icon of the scene `code` of `sku`, from the cached
/// library: the dark icon, or the normal one when the scene has no dark
/// icon. `None` when the scene has no icon.
///
/// # Errors
///
/// As for [`super::load`], and [`Error::Unknown`] if no scene has `code`.
pub fn icon_url(sku: &str, code: u16) -> Result<Option<String>, Error> {
    let (text, path) = cache::text(sku)?;
    let icons = super::library::icons(&text, &path)?;
    if let Some((_, url)) = icons.into_iter().find(|(c, _)| *c == code) {
        return Ok(Some(url));
    }
    let known = super::parse(sku, &text, &path)?
        .iter()
        .any(|s| s.code == code);
    if known {
        return Ok(None);
    }
    Err(Error::Unknown {
        sku: sku.to_owned(),
        query: code.to_string(),
    })
}

/// The file that caches the icon at `url`: the last part of its path, with
/// each character that a file name cannot carry replaced by `_`.
pub(super) fn file(url: &str) -> Result<PathBuf, Error> {
    let bad = || Error::Fetch {
        sku: String::new(),
        reason: format!("`{url}` is not the address of an icon"),
    };
    let rest = url.strip_prefix("https://").ok_or_else(bad)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (_, last) = rest.rsplit_once('/').ok_or_else(bad)?;
    let name: String = last
        .chars()
        .take(160)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.starts_with('.') {
        return Err(bad());
    }
    Ok(crate::paths::cache_dir()
        .join("scenes")
        .join("icons")
        .join(name))
}

/// The cached icon at `url`, or `None` if the cache holds none.
///
/// # Errors
///
/// [`Error::Fetch`] if `url` is not an `https` address with a file name, and
/// [`Error::Unreadable`] if the file does not read.
pub fn cached_icon(url: &str) -> Result<Option<Vec<u8>>, Error> {
    let path = file(url)?;
    match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Unreadable {
            path,
            reason: e.to_string(),
        }),
    }
}

/// The media type of an icon, from its first bytes: PNG, JPEG or WebP.
/// `None` for anything else.
#[must_use]
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn the_file_takes_the_last_part_of_the_path() {
        let path = file("https://x.test/img/ab12-morning%403x.png?v=2").expect("an icon");
        assert!(path.ends_with("scenes/icons/ab12-morning_403x.png"));
    }

    #[test]
    fn refuses_an_address_with_no_file_name() {
        for url in [
            "http://x.test/a.png",
            "https://x.test",
            "https://x.test/",
            "https://x.test/..",
        ] {
            assert_eq!(file(url).expect_err(url).code(), "scene_fetch_failed");
        }
    }

    #[test]
    fn knows_png_jpeg_and_webp() {
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(image_type(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<html>"), None);
    }
}
