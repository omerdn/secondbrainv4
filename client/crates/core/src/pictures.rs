//! Pictures of link cards (`Y4`, T8.6.7): a cover or a site's picture, fetched from where the
//! page says it is. Only `https` addresses are fetched, redirects only to `https` and at most
//! [`MAX_REDIRECTS`], no cookies are sent, at most [`MAX_BYTES`] are read within [`TIMEOUT`],
//! and a picture larger than [`MAX_SIDE`] on a side is not decoded. What is shown is made
//! smaller, at most [`SHOWN_WIDTH`] wide, so a card never holds a big picture in memory.

use std::time::Duration;

use reqwest::{Client, Url, redirect};

use crate::api::Api;

pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SIDE: u32 = 4096;
pub const SHOWN_WIDTH: u32 = 480;
pub const MAX_REDIRECTS: usize = 3;
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// A decoded picture: rows of RGBA pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Whether a picture's address may be fetched: `https` with a host.
#[must_use]
pub fn allowed(address: &str) -> Option<Url> {
    let url = Url::parse(address.trim()).ok()?;
    (url.scheme() == "https" && url.host_str().is_some_and(|host| !host.is_empty())).then_some(url)
}

/// Fetches and decodes the picture at `address`; `None` when it is not allowed, does not come,
/// is too big or is not a picture. Nothing of it is logged.
pub async fn fetch(api: &Api, address: &str) -> Option<Picture> {
    let url = allowed(address)?;
    let client = Client::builder()
        .user_agent("Routune")
        .tls_backend_preconfigured(api.tls().as_ref().clone())
        .timeout(TIMEOUT)
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || attempt.url().scheme() != "https" {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .ok()?;
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success() || response.url().scheme() != "https" {
        return None;
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()
        .flatten()
}

/// Decodes a picture within the limits and makes it at most [`SHOWN_WIDTH`] wide.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Picture> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if picture.width() > SHOWN_WIDTH {
        let height = (u64::from(picture.height()) * u64::from(SHOWN_WIDTH)
            / u64::from(picture.width()))
        .max(1);
        picture = picture.resize_exact(
            SHOWN_WIDTH,
            u32::try_from(height).ok()?,
            image::imageops::FilterType::Triangle,
        );
    }
    let rgba = picture.into_rgba8();
    Some(Picture {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests;
