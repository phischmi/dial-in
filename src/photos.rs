//! Photo storage: card and bean photos as files in `<data>/photos`.
//!
//! The browser scales photos down to JPEG before uploading (see
//! `static/app.js`), so files stay small. Only JPEG, PNG and WebP are
//! accepted, recognised by their first bytes rather than the file name.

use std::{collections::HashSet, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};

use crate::util::random_token;

/// Upper limit for one photo.
pub const MAX_BYTES: usize = 12 * 1024 * 1024;

/// Photos read together in one card scan (e.g. front and back of the
/// card, the bag, the beans).
pub const MAX_SCAN: usize = 5;

/// Unreferenced photos younger than this are kept: they may belong to a
/// scan whose form is still open.
pub const SWEEP_GRACE: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone)]
pub struct Photos {
    dir: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
}

impl Format {
    pub fn sniff(b: &[u8]) -> Option<Format> {
        if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Format::Jpeg)
        } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Format::Png)
        } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
            Some(Format::Webp)
        } else {
            None
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Format::Jpeg => "image/jpeg",
            Format::Png => "image/png",
            Format::Webp => "image/webp",
        }
    }

    fn from_ext(ext: &str) -> Option<Format> {
        match ext {
            "jpg" => Some(Format::Jpeg),
            "png" => Some(Format::Png),
            "webp" => Some(Format::Webp),
            _ => None,
        }
    }
}

/// File names we create: 22 random URL-safe characters plus extension.
/// Anything else (paths, dots, other extensions) is rejected.
pub fn valid_name(name: &str) -> Option<Format> {
    let (stem, ext) = name.split_once('.')?;
    (stem.len() == 22
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| Format::from_ext(ext))
    .flatten()
}

impl Photos {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub async fn ensure_dir(&self) -> Result<()> {
        tokio::fs::create_dir_all(&self.dir)
            .await
            .with_context(|| format!("creating {}", self.dir.display()))
    }

    /// Store a photo and return its file name.
    pub async fn save(&self, bytes: &[u8]) -> Result<String> {
        if bytes.len() > MAX_BYTES {
            bail!("photo too large");
        }
        let Some(fmt) = Format::sniff(bytes) else {
            bail!("not a JPEG, PNG or WebP image");
        };
        self.ensure_dir().await?;
        let name = format!("{}.{}", random_token(16), fmt.ext());
        tokio::fs::write(self.dir.join(&name), bytes)
            .await
            .context("writing photo")?;
        Ok(name)
    }

    /// Read a stored photo; `None` for unknown or invalid names.
    pub async fn load(&self, name: &str) -> Option<(Vec<u8>, Format)> {
        let fmt = valid_name(name)?;
        let bytes = tokio::fs::read(self.dir.join(name)).await.ok()?;
        Some((bytes, fmt))
    }

    /// Delete stored photos not in `keep` and older than `grace`: scans
    /// that were never saved, or photos replaced while a request failed.
    /// Returns how many were deleted.
    pub async fn sweep(&self, keep: &HashSet<String>, grace: Duration) -> Result<usize> {
        let mut dir = match tokio::fs::read_dir(&self.dir).await {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e).context("reading photo directory"),
        };
        let mut gone = Vec::new();
        while let Some(entry) = dir.next_entry().await? {
            let name = entry.file_name().to_string_lossy().into_owned();
            if valid_name(&name).is_none() || keep.contains(&name) {
                continue;
            }
            let old = entry
                .metadata()
                .await
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= grace);
            if old {
                gone.push(name);
            }
        }
        self.remove(&gone).await;
        Ok(gone.len())
    }

    /// Remove photos that are no longer referenced. Missing files are fine.
    pub async fn remove(&self, names: &[String]) {
        for n in names {
            if valid_name(n).is_some()
                && let Err(e) = tokio::fs::remove_file(self.dir.join(n)).await
                && e.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(file = %n, error = %e, "could not remove photo");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_strict() {
        assert_eq!(valid_name("abcdefghijklmnopqrstuv.jpg"), Some(Format::Jpeg));
        assert_eq!(
            valid_name("abcdefghijklmnopqrst-_.webp"),
            Some(Format::Webp)
        );
        assert_eq!(valid_name("abcdefghijklmnopqrstu.jpg"), None);
        assert_eq!(valid_name("abcdefghijklmnopqrstuv.jpg.png"), None);
        assert_eq!(valid_name("../../etc/passwd"), None);
        assert_eq!(valid_name("abcdefghijklmnopqrstuv.svg"), None);
        assert_eq!(valid_name("abcdefghijklmnopqrs/uv.jpg"), None);
    }

    #[test]
    fn sniff_formats() {
        assert_eq!(Format::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Format::Jpeg));
        assert_eq!(Format::sniff(b"\x89PNG\r\n\x1a\n...."), Some(Format::Png));
        assert_eq!(Format::sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(Format::Webp));
        assert_eq!(Format::sniff(b"<svg"), None);
    }

    #[tokio::test]
    async fn save_load_remove() {
        let dir = tempfile::tempdir().unwrap();
        let p = Photos::new(dir.path().join("photos"));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        let name = p.save(&jpeg).await.unwrap();
        assert!(valid_name(&name).is_some());
        assert_eq!(p.load(&name).await.unwrap().0, jpeg);
        assert!(p.save(b"<svg/>").await.is_err());
        p.remove(std::slice::from_ref(&name)).await;
        assert!(p.load(&name).await.is_none());
    }

    #[tokio::test]
    async fn sweep_keeps_referenced_and_recent() {
        let dir = tempfile::tempdir().unwrap();
        let p = Photos::new(dir.path().join("photos"));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        let kept = p.save(&jpeg).await.unwrap();
        let orphan = p.save(&jpeg).await.unwrap();
        tokio::fs::write(dir.path().join("photos/README"), b"x")
            .await
            .unwrap();
        let keep = HashSet::from([kept.clone()]);
        // Too young: nothing goes.
        assert_eq!(p.sweep(&keep, SWEEP_GRACE).await.unwrap(), 0);
        assert_eq!(p.sweep(&keep, Duration::ZERO).await.unwrap(), 1);
        assert!(p.load(&kept).await.is_some());
        assert!(p.load(&orphan).await.is_none());
        assert!(
            dir.path().join("photos/README").exists(),
            "foreign files stay"
        );
    }
}
