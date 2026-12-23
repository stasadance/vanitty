//! GPU copies of the inline images on screen.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{RenderImage, Window};
use image::{Frame, RgbaImage};
use vanitty_term::Session;
use vanitty_term::image::ImageId;

#[derive(Default)]
pub struct ImageCache {
    images: HashMap<ImageId, Arc<RenderImage>>,
}

impl ImageCache {
    /// The images named in `ids`, uploading new ones and dropping those no
    /// longer on screen.
    pub fn visible(
        &mut self,
        ids: impl Iterator<Item = ImageId>,
        session: &Session,
        window: &mut Window,
    ) -> HashMap<ImageId, Arc<RenderImage>> {
        let mut visible = HashMap::new();
        for id in ids {
            if visible.contains_key(&id) {
                continue;
            }
            let image = self.images.remove(&id).or_else(|| {
                let image = session.image(id)?;
                // GPUI takes BGRA in this type, despite its name.
                let pixels =
                    RgbaImage::from_raw(image.width, image.height, image.bgra.clone())?;
                Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
            });
            if let Some(image) = image {
                visible.insert(id, image);
            }
        }
        for (_, gone) in std::mem::replace(&mut self.images, visible.clone()) {
            let _ = window.drop_image(gone);
        }
        visible
    }
}
