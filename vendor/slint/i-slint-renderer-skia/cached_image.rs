// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

use i_slint_core::graphics::{
    Image, ImageCacheKey, ImageInner, IntSize, OpaqueImage, OpaqueImageVTable, SharedImageBuffer,
    SharedPixelBuffer, cache as core_cache,
};
use i_slint_core::items::ImageFit;
use i_slint_core::lengths::{LogicalSize, ScaleFactor};

struct SkiaCachedImage {
    image: skia_safe::Image,
    cache_key: ImageCacheKey,
}

struct PixelBytes<Pixel>(SharedPixelBuffer<Pixel>);

impl<Pixel: Clone + bytemuck::Pod> AsRef<[u8]> for PixelBytes<Pixel> {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// Wraps the pixels in Skia data that shares the buffer instead of copying it.
fn shared_pixel_data<Pixel: Clone + bytemuck::Pod + Send + Sync>(
    pixels: &SharedPixelBuffer<Pixel>,
) -> skia_safe::Data {
    skia_safe::Data::new_with_owner(PixelBytes(pixels.clone()))
}

i_slint_core::OpaqueImageVTable_static! {
    static SKIA_CACHED_IMAGE_VT for SkiaCachedImage
}

impl OpaqueImage for SkiaCachedImage {
    fn size(&self) -> IntSize {
        IntSize::new(self.image.width() as u32, self.image.height() as u32)
    }

    fn cache_key(&self) -> ImageCacheKey {
        self.cache_key.clone()
    }
}

/// The pixels of the SVG pictures that were drawn lately. Slint keeps them with the item that shows
/// the picture: an item that is made again (the next visit of a page, a list that moves on) would draw
/// the picture again, a large one for several milliseconds, and upload it as another texture.
#[derive(Default)]
struct SvgRasters {
    images: std::collections::HashMap<SvgRasterKey, (skia_safe::Image, u64)>,
    bytes: usize,
    uses: u64,
}

/// The picture, which state of its file it is, the size.
type SvgRasterKey = (ImageCacheKey, FileState, u32, u32);
/// Device, inode, last change of the inode (which nobody can set back), length. Zeros for a picture that is no file.
type FileState = (u64, u64, i64, i64, u64);

thread_local!(static SVG_RASTERS: std::cell::RefCell<SvgRasters> = Default::default());

impl SvgRasters {
    const BYTES: usize = 96 << 20;
    const COUNT: usize = 2000;

    fn size(key: &SvgRasterKey) -> usize {
        key.2 as usize * key.3 as usize * 4
    }

    fn get(&mut self, key: &SvgRasterKey) -> Option<skia_safe::Image> {
        self.uses += 1;
        let (image, used) = self.images.get_mut(key)?;
        *used = self.uses;
        Some(image.clone())
    }

    fn add(&mut self, key: SvgRasterKey, image: &skia_safe::Image) {
        if Self::size(&key) > Self::BYTES / 2 {
            return;
        }
        self.bytes += Self::size(&key);
        if let Some(_before) = self.images.insert(key.clone(), (image.clone(), self.uses)) {
            self.bytes -= Self::size(&key);
        }
        if self.bytes > Self::BYTES || self.images.len() > Self::COUNT {
            // a quarter goes at a time: the one that was used last is found by looking at all of them
            let mut by_use: Vec<_> =
                self.images.iter().map(|(k, (_, used))| (*used, k.clone())).collect();
            by_use.sort_unstable_by_key(|(used, _)| *used);
            for (_, key) in by_use {
                if self.bytes <= Self::BYTES / 4 * 3 && self.images.len() <= Self::COUNT / 4 * 3 {
                    break;
                }
                self.images.remove(&key);
                self.bytes -= Self::size(&key);
            }
        }
    }
}

/// Lets go of the pictures that [`as_skia_image`] keeps.
pub(crate) fn drop_svg_rasters() {
    // (also called when a thread ends and its variables are gone)
    let _ = SVG_RASTERS.try_with(|rasters| rasters.take());
    let _ = PIXEL_IMAGES.try_with(|images| images.take());
}

/// The Skia images of pixels that a program made itself (`Image::from_rgba8` and the like: no cache key), while the
/// program still holds the pixels. Slint keeps the image with the item that shows it: an item that is made again (the
/// home screen after a page, a row that comes back) looked at every pixel again, and Skia uploaded it as another
/// texture, which takes milliseconds for a picture as large as the screen. The same Skia image is the same texture, as
/// long as Skia has it.
///
/// An entry is found by the address of the pixels. It holds them itself, so the address is no other picture's while the
/// entry is here, and the pixels cannot change: who writes to pixels that are shared gets a copy. The entry goes when
/// nobody else holds them (see [`tidy_pixel_images`]), so it keeps no pixels alive that a program let go of. It also
/// goes when it has held the only reference to its image for a second ([`PixelImages::UNSHOWN`]): an item keeps the
/// image it shows (one that tints it keeps its tinted copy instead), so nothing shows it then. While a Skia image
/// lives, Skia keeps its texture for it, and only a texture whose image is gone can take the next picture of its size.
/// A shelf that moves shows a new picture at every step, and each went into a new texture, 0.1 to 0.3 ms more than into
/// an old one.
#[derive(Default)]
struct PixelImages {
    images: std::collections::HashMap<PixelKey, PixelImage>,
    bytes: usize,
    uses: u64,
}

/// The address of the pixels, width, height, format.
type PixelKey = (usize, u32, u32, PixelFormat);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum PixelFormat {
    Rgba8,
    Rgba8Premultiplied,
}

struct PixelImage {
    image: skia_safe::Image,
    pixels: SharedPixelBuffer<i_slint_core::graphics::Rgba8Pixel>,
    used: u64,
    /// Since when only this entry holds the image: no item shows it.
    unshown: Option<std::time::Instant>,
}

/// Whether nobody but the caller holds the image: an item that shows an image keeps it with itself.
fn held_once(image: &skia_safe::Image) -> bool {
    use skia_safe::wrapper::PointerWrapper;
    let image: &skia_bindings::SkImage = PointerWrapper::inner(image);
    // SAFETY: the image lives while it is borrowed, and this only reads its count of holders.
    unsafe { skia_bindings::C_SkRefCntBase_unique(&image._base._base) }
}

thread_local!(static PIXEL_IMAGES: std::cell::RefCell<PixelImages> = Default::default());

thread_local!(static PIXEL_TIDIERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// Held by a surface that calls [`tidy_pixel_images`] by itself (wgpu_30_surface.rs). Only while one lives on the
/// thread are the images of a program's pixels kept: with any other surface nothing would let go of the pixels a
/// program dropped.
pub(crate) struct PixelTidier(());

impl Default for PixelTidier {
    fn default() -> Self {
        PIXEL_TIDIERS.with(|tidiers| tidiers.set(tidiers.get() + 1));
        Self(())
    }
}

impl Drop for PixelTidier {
    fn drop(&mut self) {
        // (also when a thread ends and its variables are gone)
        let last = PIXEL_TIDIERS
            .try_with(|tidiers| {
                tidiers.set(tidiers.get().saturating_sub(1));
                tidiers.get() == 0
            })
            .unwrap_or(false);
        if last {
            let _ = PIXEL_IMAGES.try_with(|images| {
                images.try_borrow_mut().map(|mut images| std::mem::take(&mut *images))
            });
        }
    }
}

impl PixelImages {
    const BYTES: usize = 256 << 20;
    const COUNT: usize = 1000;
    /// Smaller pictures are made again: that is quick, and many of them are made once and dropped (a clear 1x1).
    const LEAST_PIXELS: u32 = 64 * 64;
    /// What an entry holds of its pixels: its own buffer, and the one in the data of the Skia image
    /// (`shared_pixel_data`).
    const OURS: usize = 2;
    /// How long an image that no item shows is kept: an item made again soon finds it (the home screen after a page
    /// shows the picture the page showed), and a texture that is let go of soon takes the next picture of its size.
    const UNSHOWN: std::time::Duration = std::time::Duration::from_secs(1);

    fn key(
        buffer: &SharedImageBuffer,
    ) -> Option<(PixelKey, &SharedPixelBuffer<i_slint_core::graphics::Rgba8Pixel>)> {
        if PIXEL_TIDIERS.with(std::cell::Cell::get) == 0 {
            return None;
        }
        let (pixels, format) = match buffer {
            SharedImageBuffer::RGBA8(pixels) => (pixels, PixelFormat::Rgba8),
            SharedImageBuffer::RGBA8Premultiplied(pixels) => {
                (pixels, PixelFormat::Rgba8Premultiplied)
            }
            // the RGB8 of a video: another picture in every frame, and made into RGBA8 by a copy
            _ => return None,
        };
        if pixels.width().saturating_mul(pixels.height()) < Self::LEAST_PIXELS
            || pixels.holders() == 0
        {
            return None;
        }
        Some((
            (pixels.as_bytes().as_ptr() as usize, pixels.width(), pixels.height(), format),
            pixels,
        ))
    }

    fn size(key: &PixelKey) -> usize {
        key.1 as usize * key.2 as usize * 4
    }

    fn get(&mut self, key: &PixelKey) -> Option<skia_safe::Image> {
        self.uses += 1;
        let entry = self.images.get_mut(key)?;
        entry.used = self.uses;
        entry.unshown = None;
        Some(entry.image.clone())
    }

    fn add(
        &mut self,
        key: PixelKey,
        pixels: &SharedPixelBuffer<i_slint_core::graphics::Rgba8Pixel>,
        image: &skia_safe::Image,
    ) {
        if Self::size(&key) > Self::BYTES / 4 {
            return;
        }
        // pictures that are made and dropped one after the other (an animation drawn by the program) leave
        // nothing behind
        self.tidy();
        let entry = PixelImage {
            image: image.clone(),
            pixels: pixels.clone(),
            used: self.uses,
            unshown: None,
        };
        if self.images.insert(key, entry).is_none() {
            self.bytes += Self::size(&key);
        }
        if self.bytes > Self::BYTES || self.images.len() > Self::COUNT {
            // a quarter goes at a time: the one that was used last is found by looking at all of them
            let mut by_use: Vec<_> =
                self.images.iter().map(|(k, entry)| (entry.used, *k)).collect();
            by_use.sort_unstable_by_key(|(used, _)| *used);
            for (_, key) in by_use {
                if self.bytes <= Self::BYTES / 4 * 3 && self.images.len() <= Self::COUNT / 4 * 3 {
                    break;
                }
                self.images.remove(&key);
                self.bytes -= Self::size(&key);
            }
        }
    }

    /// Lets go of the entries whose pixels nobody else holds: no picture can show them again. The pixels of one picture
    /// drawn both as RGBA8 and premultiplied have two entries, and both are counted. (A cache of another thread that
    /// holds the same pixels is not: its entries stay until the program lets go there too, or the limits push them
    /// out.)
    fn tidy(&mut self) {
        let mut ours = std::collections::HashMap::<usize, usize>::with_capacity(self.images.len());
        for key in self.images.keys() {
            *ours.entry(key.0).or_default() += Self::OURS;
        }
        let before = self.images.len();
        self.images.retain(|key, entry| entry.pixels.holders() > ours[&key.0]);
        if self.images.len() != before {
            self.bytes = self.images.keys().map(Self::size).sum();
        }
    }

    /// Lets go of the images that only their entry has held for [`Self::UNSHOWN`] (between two looks at least that far
    /// apart). Only the surface calls this, between frames, when an item that shows an image holds it or its tinted
    /// copy.
    fn let_go_of_unshown(&mut self, now: std::time::Instant) {
        let before = self.images.len();
        self.images.retain(|_, entry| {
            if !held_once(&entry.image) {
                entry.unshown = None;
                return true;
            }
            now.saturating_duration_since(*entry.unshown.get_or_insert(now)) < Self::UNSHOWN
        });
        if self.images.len() != before {
            self.bytes = self.images.keys().map(Self::size).sum();
        }
    }
}

/// Lets go of the Skia images of pixels that their program dropped, and of those that no item showed for a while.
/// Called by the surface every 60 frames, every 5 s while it draws, and every 30 s after it stopped drawing until
/// nothing is kept (and the first part before a new one is kept).
pub(crate) fn tidy_pixel_images() {
    let _ = PIXEL_IMAGES.try_with(|images| {
        if let Ok(mut images) = images.try_borrow_mut() {
            images.tidy();
            images.let_go_of_unshown(std::time::Instant::now());
        }
    });
}

/// Whether any Skia image of a program's pixels is kept (also when that cannot be told now).
pub(crate) fn pixel_images_kept() -> bool {
    PIXEL_IMAGES
        .try_with(|images| images.try_borrow().map_or(true, |images| !images.images.is_empty()))
        .unwrap_or(false)
}

/// What tells the picture of an SVG from any other; `None` when its pixels must not be kept. Slint names a file by its
/// path and the second of its last change: that is enough for the few seconds its own cache keeps a picture, but not
/// for pixels.
fn svg_raster_key(
    image: &Image,
    (key, stands_alone): (&ImageCacheKey, bool),
    (width, height): (u32, u32),
) -> Option<SvgRasterKey> {
    if *key == ImageCacheKey::Invalid || !stands_alone {
        return None;
    }
    let state = match image.path() {
        None => FileState::default(),
        #[cfg(unix)]
        Some(path) => {
            use std::os::unix::fs::MetadataExt;
            let m = std::fs::metadata(path).ok()?;
            let changed =
                std::time::Duration::new(m.ctime().try_into().ok()?, m.ctime_nsec() as u32);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
            // a file that was written a moment ago may be another one by now, with the same time
            if now.checked_sub(changed)? < std::time::Duration::from_secs(1) {
                return None;
            }
            (m.dev(), m.ino(), m.ctime(), m.ctime_nsec(), m.len())
        }
        #[cfg(not(unix))]
        Some(_) => return None,
    };
    Some((key.clone(), state, width, height))
}

/// `transform_scale` is how much the canvas transform magnifies the image,
/// see [`i_slint_core::graphics::transformed_scalable_render_size`].
pub(crate) fn as_skia_image(
    image: Image,
    target_size_fn: &dyn Fn() -> LogicalSize,
    image_fit: ImageFit,
    scale_factor: ScaleFactor,
    transform_scale: f32,
    canvas: &skia_safe::Canvas,
    surface: Option<&dyn crate::Surface>,
) -> Option<skia_safe::Image> {
    let image_inner: &ImageInner = (&image).into();
    match image_inner {
        ImageInner::None => None,
        ImageInner::EmbeddedImage { buffer, cache_key } => {
            if let Some(ImageInner::BackendStorage(cached)) =
                core_cache::lookup_cached_image(cache_key)
                && let Some(img) = skia_cached_image(&cached)
            {
                return Some(img);
            }
            if *cache_key == ImageCacheKey::Invalid
                && let Some((key, pixels)) = PixelImages::key(buffer)
            {
                if let Ok(Some(image)) =
                    PIXEL_IMAGES.try_with(|images| images.borrow_mut().get(&key))
                {
                    return Some(image);
                }
                let image = image_buffer_to_skia_image(buffer)?;
                let _ =
                    PIXEL_IMAGES.try_with(|images| images.borrow_mut().add(key, pixels, &image));
                return Some(image);
            }
            let result = image_buffer_to_skia_image(buffer);
            if let Some(img) = result.as_ref() {
                core_cache::replace_cached_image(
                    cache_key.clone(),
                    ImageInner::BackendStorage(vtable::VRc::into_dyn(vtable::VRc::new(
                        SkiaCachedImage { image: img.clone(), cache_key: cache_key.clone() },
                    ))),
                )
            }
            result
        }
        ImageInner::Svg(svg) => {
            // Query target_width/height here again to ensure that changes will invalidate the item rendering cache.
            let target_size = i_slint_core::graphics::transformed_scalable_render_size(
                svg.size(),
                image_fit,
                target_size_fn(),
                scale_factor,
                Default::default(),
                transform_scale,
            )?;
            let size = (target_size.width, target_size.height);
            let key = svg_raster_key(&image, (svg.cache_key(), svg.stands_alone()), size);
            if let Some(key) = &key
                && let Ok(Some(image)) =
                    SVG_RASTERS.try_with(|rasters| rasters.borrow_mut().get(key))
            {
                return Some(image);
            }
            let SharedImageBuffer::RGBA8Premultiplied(pixels) =
                svg.render(Some(target_size)).ok()?
            else {
                unreachable!()
            };

            let image_info = crate::image_info(
                skia_safe::ISize::new(pixels.width() as i32, pixels.height() as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
            );

            let image = skia_safe::images::raster_from_data(
                &image_info,
                shared_pixel_data(&pixels),
                pixels.width() as usize * 4,
            )?;
            if let Some(key) = key {
                let _ = SVG_RASTERS.try_with(|rasters| rasters.borrow_mut().add(key, &image));
            }
            Some(image)
        }
        ImageInner::BackendStorage(x) => skia_cached_image(x),
        ImageInner::BorrowedOpenGLTexture(texture) => {
            surface.and_then(|surface| surface.import_opengl_texture(canvas, texture))
        }
        ImageInner::NineSlice(n) => as_skia_image(
            n.image(),
            target_size_fn,
            ImageFit::Preserve,
            scale_factor,
            transform_scale,
            canvas,
            surface,
        ),
        ImageInner::AnimatedImage(animated) => as_skia_image(
            animated.first_frame(),
            target_size_fn,
            image_fit,
            scale_factor,
            transform_scale,
            canvas,
            surface,
        ),
        #[cfg(any(feature = "unstable-wgpu-29", feature = "unstable-wgpu-30"))]
        ImageInner::WGPUTexture(any_wgpu_texture) => {
            surface.and_then(|surface| surface.import_wgpu_texture(canvas, any_wgpu_texture))
        }
        _ => image_inner
            .render_to_buffer(None)
            .and_then(|buffer| image_buffer_to_skia_image(&buffer)),
    }
}

fn skia_cached_image(storage: &vtable::VRc<OpaqueImageVTable>) -> Option<skia_safe::Image> {
    vtable::VRc::borrow(storage).downcast::<SkiaCachedImage>().map(|x| x.image.clone())
}

fn image_buffer_to_skia_image(buffer: &SharedImageBuffer) -> Option<skia_safe::Image> {
    // Report fully opaque images as such to Skia. This allows Skia to skip
    // reading destination pixels back when blending, which is particularly
    // important for the software renderer when it renders directly into
    // write-combined (uncached) frame buffer memory, where CPU reads are an
    // order of magnitude slower than writes. The scan happens once per image;
    // the resulting skia_safe::Image is cached.
    fn opaque_or(rgba_bytes: &[u8], alpha_type: skia_safe::AlphaType) -> skia_safe::AlphaType {
        if rgba_bytes.as_chunks::<4>().0.iter().all(|px| px[3] == 255) {
            skia_safe::AlphaType::Opaque
        } else {
            alpha_type
        }
    }

    let (data, bpl, size, color_type, alpha_type) = match buffer {
        SharedImageBuffer::RGB8(pixels) => {
            // RGB888 with one byte per component is not supported by Skia right now. Convert once to RGBA8 :-(
            let mut rgba = Vec::with_capacity(pixels.as_bytes().len() / 3 * 4);
            rgba.extend(
                pixels.as_bytes().as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]),
            );
            (
                skia_safe::Data::new_with_owner(rgba),
                pixels.width() as usize * 4,
                pixels.size(),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Opaque,
            )
        }
        SharedImageBuffer::RGBA8(pixels) => (
            shared_pixel_data(pixels),
            pixels.width() as usize * 4,
            pixels.size(),
            skia_safe::ColorType::RGBA8888,
            opaque_or(pixels.as_bytes(), skia_safe::AlphaType::Unpremul),
        ),
        SharedImageBuffer::RGBA8Premultiplied(pixels) => (
            shared_pixel_data(pixels),
            pixels.width() as usize * 4,
            pixels.size(),
            skia_safe::ColorType::RGBA8888,
            opaque_or(pixels.as_bytes(), skia_safe::AlphaType::Premul),
        ),
        #[cfg(feature = "image-pixel-format-rgb565")]
        SharedImageBuffer::RGB565(pixels) => (
            shared_pixel_data(pixels),
            pixels.width() as usize * 2,
            pixels.size(),
            skia_safe::ColorType::RGB565,
            skia_safe::AlphaType::Opaque,
        ),
        #[cfg(feature = "image-pixel-format-gray8")]
        SharedImageBuffer::Gray8(pixels) => (
            shared_pixel_data(pixels),
            pixels.width() as usize,
            pixels.size(),
            skia_safe::ColorType::Gray8,
            skia_safe::AlphaType::Opaque,
        ),
        _ => return None,
    };
    let image_info = crate::image_info(
        skia_safe::ISize::new(size.width as i32, size.height as i32),
        color_type,
        alpha_type,
    );
    skia_safe::images::raster_from_data(&image_info, data, bpl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_core::graphics::{Rgb8Pixel, load_image_from_embedded_data};
    use i_slint_core::slice::Slice;

    static RED_PNG: &[u8] = include_bytes!("../../../tests/screenshots/cases/image/tiny-1x1.png");

    fn to_skia(image: Image) -> skia_safe::Image {
        let mut surface = skia_safe::surfaces::raster_n32_premul((1, 1)).unwrap();
        as_skia_image(
            image,
            &|| LogicalSize::new(1., 1.),
            ImageFit::Fill,
            ScaleFactor::new(1.),
            1.,
            surface.canvas(),
            None,
        )
        .unwrap()
    }

    #[test]
    fn keyed_images_share_skia_image() {
        let load =
            || load_image_from_embedded_data(Slice::from_slice(RED_PNG), Slice::from_slice(b"png"));
        let (first, second) = (load(), load());
        let first = to_skia(first);
        let second = to_skia(second);
        assert_eq!(first.unique_id(), second.unique_id());
        let pixels = first.peek_pixels().unwrap();
        assert_eq!(pixels.color_type(), skia_safe::ColorType::RGBA8888);
        assert_eq!(pixels.bytes().unwrap(), &[255, 0, 0, 255]);
    }

    #[test]
    fn images_without_cache_key_keep_their_pixels() {
        let rgb = |pixel: &[u8]| {
            Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(pixel, 1, 1))
        };
        let red = to_skia(rgb(&[255, 0, 0]));
        let blue = to_skia(rgb(&[0, 0, 255]));
        assert_eq!(red.peek_pixels().unwrap().bytes().unwrap(), &[255, 0, 0, 255]);
        assert_eq!(blue.peek_pixels().unwrap().bytes().unwrap(), &[0, 0, 255, 255]);
    }

    fn rgba(
        width: u32,
        height: u32,
        value: u8,
    ) -> SharedPixelBuffer<i_slint_core::graphics::Rgba8Pixel> {
        SharedPixelBuffer::clone_from_slice(
            &vec![value; (width * height * 4) as usize],
            width,
            height,
        )
    }

    fn kept() -> usize {
        PIXEL_IMAGES.with(|images| images.borrow().images.len())
    }

    #[test]
    fn program_pixels_are_one_skia_image_while_held() {
        let _tidier = PixelTidier::default();
        let pixels = rgba(64, 64, 7);
        let first = to_skia(Image::from_rgba8(pixels.clone()));
        let second = to_skia(Image::from_rgba8(pixels.clone()));
        assert_eq!(first.unique_id(), second.unique_id());
        assert_eq!(kept(), 1);
        // small ones are made again
        let small = rgba(8, 8, 7);
        let (a, b) = (to_skia(Image::from_rgba8(small.clone())), to_skia(Image::from_rgba8(small)));
        assert_ne!(a.unique_id(), b.unique_id());
        assert_eq!(kept(), 1);
        drop((first, second));
        tidy_pixel_images();
        assert_eq!(kept(), 1, "the program still holds the pixels");
        assert!(pixel_images_kept());
        drop(pixels);
        tidy_pixel_images();
        assert_eq!(kept(), 0);
        assert!(!pixel_images_kept());
    }

    #[test]
    fn written_pixels_are_another_picture() {
        let _tidier = PixelTidier::default();
        let mut pixels = rgba(64, 64, 1);
        let first = to_skia(Image::from_rgba8(pixels.clone()));
        // the entry shares the pixels: who writes to them gets a copy
        pixels.make_mut_bytes()[0] = 200;
        let second = to_skia(Image::from_rgba8(pixels.clone()));
        assert_ne!(first.unique_id(), second.unique_id());
        assert_eq!(first.peek_pixels().unwrap().bytes().unwrap()[0], 1);
        assert_eq!(second.peek_pixels().unwrap().bytes().unwrap()[0], 200);
        drop((first, second, pixels));
        tidy_pixel_images();
        assert_eq!(kept(), 0);
    }

    #[test]
    fn pixels_drawn_in_two_formats_are_let_go() {
        let _tidier = PixelTidier::default();
        let pixels = rgba(64, 64, 9);
        let plain = to_skia(Image::from_rgba8(pixels.clone()));
        let premultiplied = to_skia(Image::from_rgba8_premultiplied(pixels.clone()));
        assert_ne!(plain.unique_id(), premultiplied.unique_id());
        assert_eq!(kept(), 2);
        drop((plain, premultiplied));
        tidy_pixel_images();
        assert_eq!(kept(), 2, "the program still holds the pixels");
        drop(pixels);
        tidy_pixel_images();
        assert_eq!(kept(), 0);
    }

    #[test]
    fn a_new_picture_lets_go_of_dropped_ones() {
        let _tidier = PixelTidier::default();
        for value in 0..10 {
            drop(to_skia(Image::from_rgba8(rgba(64, 64, value))));
        }
        // each one was dropped before the next was kept
        assert_eq!(kept(), 1);
    }

    #[test]
    fn images_no_item_shows_are_let_go_after_a_while() {
        let _tidier = PixelTidier::default();
        let pixels = rgba(64, 64, 5);
        let at = |later: std::time::Duration| {
            PIXEL_IMAGES.with(|images| {
                images.borrow_mut().let_go_of_unshown(std::time::Instant::now() + later)
            })
        };
        let long = PixelImages::UNSHOWN * 2;
        let shown = to_skia(Image::from_rgba8(pixels.clone()));
        let id = shown.unique_id();
        at(Default::default());
        at(long);
        assert_eq!(kept(), 1, "an item shows it");
        drop(shown);
        at(Default::default());
        assert_eq!(kept(), 1, "not shown for a moment");
        // found again: the time starts over
        let again = to_skia(Image::from_rgba8(pixels.clone()));
        assert_eq!(again.unique_id(), id);
        drop(again);
        at(long);
        assert_eq!(kept(), 1, "not shown since this look");
        at(long * 2);
        assert_eq!(kept(), 0);
        assert_ne!(
            to_skia(Image::from_rgba8(pixels.clone())).unique_id(),
            id,
            "the program still holds the pixels"
        );
    }

    #[test]
    fn pixels_are_kept_only_while_a_surface_tidies() {
        let pixels = rgba(64, 64, 3);
        let (a, b) = (
            to_skia(Image::from_rgba8(pixels.clone())),
            to_skia(Image::from_rgba8(pixels.clone())),
        );
        assert_ne!(a.unique_id(), b.unique_id(), "no surface lets go of them");
        assert_eq!(kept(), 0);
        let (first, second) = (PixelTidier::default(), PixelTidier::default());
        let c = to_skia(Image::from_rgba8(pixels.clone()));
        assert_eq!(c.unique_id(), to_skia(Image::from_rgba8(pixels.clone())).unique_id());
        drop(first);
        assert_eq!(kept(), 1, "another surface still tidies");
        drop(second);
        assert_eq!(kept(), 0);
    }
}
