use anyhow::{Result, ensure};
use eframe::egui::ColorImage;
use std::{
    io::{Cursor, Read},
    time::Duration,
};

pub fn load(url: &str) -> Result<ColorImage> {
    ensure!(
        crate::discovery::thumbnail_url(url),
        "Endereço de miniatura inválido."
    );
    static PROVIDER: std::sync::Once = std::sync::Once::new();
    PROVIDER.call_once(|| {
        // Thumbnail-only TLS: ring keeps GNU-LLVM builds portable and small.
        // The deprecation concerns post-quantum support; certificate validation stays enabled.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(8)))
            .build(),
    );
    let mut response = agent.get(url).call()?;
    let mut data = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= 2 * 1024 * 1024, "Miniatura muito grande.");
    decode(&data)
}

fn decode(data: &[u8]) -> Result<ColorImage> {
    let dimensions = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()?
        .into_dimensions()?;
    ensure!(
        u64::from(dimensions.0) * u64::from(dimensions.1) <= 2_000_000,
        "Dimensões de miniatura inválidas."
    );
    let decoded = image::load_from_memory(data)?;
    let rgba = if dimensions.0 > 320 || dimensions.1 > 180 {
        decoded.thumbnail(320, 180)
    } else {
        decoded
    }
    .to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn youtube_webp_thumbnails_are_decoded() {
        let pixels = [255, 0, 0, 255, 0, 255, 0, 255];
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&pixels, 2, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        let image = super::decode(&bytes).unwrap();
        assert_eq!(image.size, [2, 1]);
        assert_eq!(image.pixels[0].to_array(), [255, 0, 0, 255]);
        assert_eq!(image.pixels[1].to_array(), [0, 255, 0, 255]);
    }
}
