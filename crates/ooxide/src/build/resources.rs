//! Files a document refers to: data URIs, files the caller passes, and files under the base
//! directory. Nothing is fetched over the network, and nothing is read outside the base.

use crate::Options;
use crate::model::Image;
use base64::Engine;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Resources {
    base: Option<PathBuf>,
    given: HashMap<String, Arc<[u8]>>,
}

pub struct LoadedImage {
    pub image: Image,
    /// Natural size in px.
    pub size: (f32, f32),
}

impl Resources {
    pub fn new(options: &Options) -> Resources {
        Resources {
            base: options
                .base_directory
                .as_ref()
                .and_then(|base| base.canonicalize().ok()),
            given: options.resources.clone(),
        }
    }

    pub fn read(&self, reference: &str) -> Option<Arc<[u8]>> {
        let reference = reference.trim();
        if let Some(data) = reference.strip_prefix("data:") {
            return decode_data_uri(data).map(Arc::from);
        }
        if let Some(bytes) = self.given.get(reference) {
            return Some(bytes.clone());
        }
        let without_query = reference.split(['?', '#']).next().unwrap_or(reference);
        if let Some(bytes) = self.given.get(without_query) {
            return Some(bytes.clone());
        }
        if reference.contains("://") && !reference.starts_with("file://") {
            return None;
        }
        let base = self.base.as_ref()?;
        let relative = percent_decode(without_query.trim_start_matches("file://"));
        let candidate = base.join(relative.trim_start_matches('/'));
        let resolved = candidate.canonicalize().ok()?;
        if !resolved.starts_with(base) || !resolved.is_file() {
            return None;
        }
        std::fs::read(resolved).ok().map(Arc::from)
    }

    pub fn image(&self, source: &str) -> Result<LoadedImage, String> {
        let shown = if source.len() > 60 {
            format!("{}…", source.chars().take(60).collect::<String>())
        } else {
            source.to_string()
        };
        let Some(bytes) = self.read(source) else {
            return Err(
                if source.starts_with("http://") || source.starts_with("https://") {
                    format!("image {shown} is remote: ooxide does not fetch, pass it in resources")
                } else {
                    format!(
                        "image {shown} was not found: pass it in resources or under base_directory"
                    )
                },
            );
        };
        if let Some(size) = super::svg::file_size(&bytes) {
            return Ok(LoadedImage {
                image: Image {
                    bytes,
                    extension: "svg",
                    content_type: "image/svg+xml",
                },
                size,
            });
        }
        let kind = imagesize::image_type(&bytes)
            .map_err(|_| format!("image {shown} is not a known format"))?;
        let (extension, content_type) = match kind {
            imagesize::ImageType::Png => ("png", "image/png"),
            imagesize::ImageType::Jpeg => ("jpeg", "image/jpeg"),
            imagesize::ImageType::Gif => ("gif", "image/gif"),
            imagesize::ImageType::Bmp => ("bmp", "image/bmp"),
            imagesize::ImageType::Tiff => ("tiff", "image/tiff"),
            other => {
                return Err(format!(
                    "image {shown} is {other:?}, which Word cannot show: use PNG or JPEG"
                ));
            }
        };
        let size = imagesize::blob_size(&bytes).map_err(|_| format!("image {shown} is damaged"))?;
        Ok(LoadedImage {
            image: Image {
                bytes,
                extension,
                content_type,
            },
            size: (size.width.max(1) as f32, size.height.max(1) as f32),
        })
    }
}

fn decode_data_uri(data: &str) -> Option<Vec<u8>> {
    let (header, payload) = data.split_once(',')?;
    if header.ends_with(";base64") {
        let cleaned: String = payload
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        base64::engine::general_purpose::STANDARD
            .decode(cleaned.as_bytes())
            .or_else(|_| {
                base64::engine::general_purpose::STANDARD_NO_PAD
                    .decode(cleaned.trim_end_matches('=').as_bytes())
            })
            .ok()
    } else {
        Some(percent_decode(payload).into_bytes())
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[index + 1..index + 3], 16)
        {
            out.push(byte);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    #[test]
    fn data_uris_decode_and_files_stay_inside_the_base_directory() {
        let resources = Resources::new(&Options::default());
        let image = resources.image(PIXEL).expect("png");
        assert_eq!(image.size, (1.0, 1.0));
        assert_eq!(image.image.extension, "png");
        assert!(resources.read("/etc/passwd").is_none());

        let base = std::env::temp_dir();
        let resources = Resources::new(&Options {
            base_directory: Some(base),
            ..Options::default()
        });
        assert!(resources.read("../../../../../../etc/passwd").is_none());
        assert!(resources.image("https://example.org/a.png").is_err());
    }
}
