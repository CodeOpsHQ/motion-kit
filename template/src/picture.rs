// SPDX-License-Identifier: MIT
//! Pictures from files, for the `image` element: PNG, JPG, WebP and SVG.
//!
//! Opening a file only reads its size. The pixels are read when a scene is drawn and not kept, so a
//! scene file with many large photos still needs little memory.
use crate::paint::R;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use resvg::usvg::{self, FontFamily, FontResolver, FontdbResolver, fontdb};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use tiny_skia::{Pixmap, Transform};

#[derive(Debug)]
pub struct Picture {
    path: PathBuf,
    /// Width and height in its own pixels, the way it is shown.
    pub size: (f32, f32),
    svg: Option<Box<usvg::Tree>>,
    /// Fonts that an SVG asks for and this computer doesn't have.
    pub missing_fonts: Vec<String>,
}

impl Picture {
    pub fn open(path: &Path) -> Result<Picture, String> {
        let path = path.to_path_buf();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
            let (tree, missing_fonts) = read_svg(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let size = (tree.size().width(), tree.size().height());
            return Ok(Picture { path, size, svg: Some(Box::new(tree)), missing_fonts });
        }
        let mut d = decoder(&path)?;
        let (w, h) = d.dimensions();
        let size = match turn(&mut d) {
            Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH => (h, w),
            _ => (w, h),
        };
        Ok(Picture { path, size: (size.0 as f32, size.1 as f32), svg: None, missing_fonts: vec![] })
    }

    /// Sharp at every size.
    pub fn is_svg(&self) -> bool {
        self.svg.is_some()
    }

    /// Reads all of it: a file can have a good start and be broken after it.
    pub fn verify(&self) -> Result<(), String> {
        if self.is_svg() { Ok(()) } else { self.pixels().map(|_| ()) }
    }

    /// `part` of the picture, `w` x `h` px large. `hard`: when it gets bigger, its pixels become
    /// squares instead of a smooth picture.
    pub fn draw(&self, part: R, w: u32, h: u32, hard: bool) -> Result<Pixmap, String> {
        let fail = |e: String| format!("{}: {e}", self.path.display());
        let mut pix = Pixmap::new(w, h).ok_or_else(|| fail(format!("can't be drawn {w}x{h} px large")))?;
        let (kx, ky) = (w as f32 / part.w, h as f32 / part.h);
        if let Some(tree) = &self.svg {
            resvg::render(tree, Transform::from_scale(kx, ky).pre_translate(-part.x, -part.y), &mut pix.as_mut());
            return Ok(pix);
        }
        let (iw, ih) = (self.size.0 as u32, self.size.1 as u32);
        let img = self.pixels()?;
        if img.dimensions() != (iw, ih) {
            return Err(fail("the file changed while it was read".into()));
        }
        let alg = if hard && kx >= 1.0 && ky >= 1.0 { ResizeAlg::Nearest } else { ResizeAlg::Convolution(FilterType::Lanczos3) };
        let opts = ResizeOptions::new().resize_alg(alg).crop(part.x as f64, part.y as f64, part.w as f64, part.h as f64);
        let src = Image::from_vec_u8(iw, ih, img.into_raw(), PixelType::U8x4).map_err(|e| fail(e.to_string()))?;
        let mut dst = Image::from_slice_u8(w, h, pix.data_mut(), PixelType::U8x4).map_err(|e| fail(e.to_string()))?;
        Resizer::new().resize(&src, &mut dst, &opts).map_err(|e| fail(e.to_string()))?;
        for p in pix.pixels_mut() {
            let c = tiny_skia::ColorU8::from_rgba(p.red(), p.green(), p.blue(), p.alpha());
            if c.alpha() < 255 {
                *p = c.premultiply();
            }
        }
        Ok(pix)
    }

    /// Every pixel, upright and in sRGB.
    fn pixels(&self) -> Result<RgbaImage, String> {
        let mut d = decoder(&self.path)?;
        let (turn, profile) = (turn(&mut d), d.icc_profile().ok().flatten());
        let mut img = DynamicImage::from_decoder(d).map_err(|e| format!("{}: {e}", self.path.display()))?;
        img.apply_orientation(turn);
        let mut img = img.into_rgba8();
        if let Some(p) = profile {
            to_srgb(&mut img, &p);
        }
        Ok(img)
    }
}

fn decoder(path: &Path) -> Result<impl ImageDecoder + use<>, String> {
    let fail = |e: String| format!("{}: {e}", path.display());
    // the format comes from the content: a .png that is a JPG inside works too
    let r = std::fs::File::open(path).and_then(|f| ImageReader::new(std::io::BufReader::new(f)).with_guessed_format()).map_err(|e| fail(e.to_string()))?;
    if !r.format().is_some_and(|f| f.reading_enabled()) {
        return Err(fail("not a PNG, JPG, WebP or SVG picture (save others, like HEIC or AVIF, as PNG or JPG first)".into()));
    }
    r.into_decoder().map_err(|e| fail(e.to_string()))
}

/// How the camera was held: phones save the photo as the sensor saw it, with a note how to turn it.
fn turn(d: &mut impl ImageDecoder) -> Orientation {
    d.orientation().unwrap_or(Orientation::NoTransforms)
}

/// Photos of phones and screenshots of Macs often have the colors of a larger color space
/// (Display P3); without this they would look pale.
fn to_srgb(img: &mut RgbaImage, profile: &[u8]) {
    let Ok(p) = ColorProfile::new_from_slice(profile) else { return };
    if p.color_space != DataColorSpace::Rgb {
        return;
    }
    let Ok(t) = p.create_transform_8bit(Layout::Rgba, &ColorProfile::new_srgb(), Layout::Rgba, TransformOptions::default()) else { return };
    // most profiles just say "sRGB": then the picture stays exactly as it is
    let sample: Vec<u8> = (0..216u32).flat_map(|i| [(i % 6 * 51) as u8, (i / 6 % 6 * 51) as u8, (i / 36 * 51) as u8, 255]).collect();
    let mut out = vec![0; sample.len()];
    if t.transform(&sample, &mut out).is_err() || sample.iter().zip(&out).all(|(a, b)| a.abs_diff(*b) <= 2) {
        return;
    }
    let row = img.width() as usize * 4;
    let mut before = vec![0; row];
    for line in img.chunks_exact_mut(row) {
        before.copy_from_slice(line);
        if t.transform(&before, line).is_err() {
            line.copy_from_slice(&before);
        }
    }
}

// ---------------------------------------------------------------- SVG

fn read_svg(path: &Path) -> Result<(usvg::Tree, Vec<String>), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let opts = usvg::Options { resources_dir: path.parent().map(Path::to_path_buf), font_family: "Inter".into(), ..Default::default() };
    let fonts = Fonts { all: FontdbResolver::new(|| FONTS.clone()), missing: Mutex::default() };
    let tree = usvg::Tree::from_data(&data, &opts, &usvg::Resolvers { font: &fonts, ..Default::default() }).map_err(|e| e.to_string())?;
    Ok((tree, fonts.missing.into_inner().unwrap()))
}

/// Fonts for the text in an SVG: the built-in ones, then those of this computer. They are only
/// looked for when there is an SVG with text.
static FONTS: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| {
    let mut db = fontdb::Database::new();
    crate::fonts::builtin().into_iter().for_each(|f| db.load_font_data(f));
    // the file with all weights of Inter calls itself "Inter Variable", but people write "Inter"
    let inter = db.faces().find(|f| f.families[0].0 == "Inter Variable").cloned();
    if let Some(mut f) = inter {
        f.families.push(("Inter".into(), fontdb::Language::English_UnitedStates));
        db.remove_face(f.id);
        db.push_face_info(f);
    }
    db.load_system_fonts();
    // also what a text gets when its own font is missing, the same on every computer
    db.set_serif_family("Inter");
    db.set_sans_serif_family("Inter");
    db.set_monospace_family("JetBrains Mono");
    Arc::new(db)
});

/// Finds the fonts, and remembers the ones that aren't there.
struct Fonts {
    all: FontdbResolver,
    missing: Mutex<Vec<String>>,
}

impl FontResolver for Fonts {
    fn select_font(&self, font: &usvg::Font) -> Option<usvg::FontKey> {
        if let Some(FontFamily::Named(name)) = font.families().first() {
            let query = fontdb::Query { families: &[fontdb::Family::Name(name)], ..Default::default() };
            let mut missing = self.missing.lock().unwrap();
            if FONTS.query(&query).is_none() && !missing.contains(name) {
                missing.push(name.clone());
            }
        }
        self.all.select_font(font)
    }
    fn select_fallback(&self, c: char, font: &usvg::Font, used: &[usvg::FontKey]) -> Option<usvg::FontKey> {
        self.all.select_fallback(c, font, used)
    }
    fn load(&self, key: usvg::FontKey) -> Option<usvg::FontData> {
        self.all.load(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;
    use image::codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder};

    /// A new file in a folder of its own.
    fn file(name: &str, data: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("motion-picture-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), data).unwrap();
        dir.join(name)
    }

    /// 40 x 30 px, every pixel another color.
    fn colors() -> RgbaImage {
        RgbaImage::from_fn(40, 30, |x, y| image::Rgba([x as u8 * 6, y as u8 * 8, (x * y % 256) as u8, 255]))
    }

    fn png(img: &RgbaImage, profile: Option<Vec<u8>>) -> Vec<u8> {
        let mut out = vec![];
        let mut enc = PngEncoder::new(&mut out);
        if let Some(p) = profile {
            enc.set_icc_profile(p).unwrap();
        }
        enc.write_image(img, img.width(), img.height(), image::ExtendedColorType::Rgba8).unwrap();
        out
    }

    fn all(p: &Picture) -> R {
        R::new(0.0, 0.0, p.size.0, p.size.1)
    }

    fn at(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let c = p.pixel(x, y).unwrap();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }

    #[test]
    fn a_picture_at_its_own_size_stays_exactly_the_same() {
        let img = colors();
        let mut webp = vec![];
        WebPEncoder::new_lossless(&mut webp).write_image(&img, 40, 30, image::ExtendedColorType::Rgba8).unwrap();
        // the ending may be wrong, the content counts; a profile that says "sRGB" changes nothing
        let srgb = ColorProfile::new_srgb().encode().unwrap();
        for (name, data) in [("a.png", png(&img, None)), ("b.jpg", png(&img, None)), ("c.png", png(&img, Some(srgb))), ("d.webp", webp)] {
            let p = Picture::open(&file(name, &data)).unwrap();
            assert_eq!(p.size, (40.0, 30.0));
            assert_eq!(p.draw(all(&p), 40, 30, false).unwrap().data(), img.as_raw(), "{name}");
            let part = p.draw(R::new(10.0, 5.0, 8.0, 4.0), 8, 4, false).unwrap();
            assert_eq!(at(&part, 7, 3), img.get_pixel(17, 8).0, "{name}");
        }
    }

    #[test]
    fn photos_are_upright_and_keep_their_colors() {
        // a phone held upright: the sensor's picture is wide, and the note says "turn it right"
        let wide = image::RgbImage::from_fn(64, 32, |x, _| image::Rgb(if x < 32 { [200, 30, 30] } else { [30, 30, 200] }));
        let note = [b"II*\0".as_slice(), &[8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0]].concat();
        let mut jpg = vec![];
        let mut enc = JpegEncoder::new_with_quality(&mut jpg, 95);
        enc.set_exif_metadata(note).unwrap();
        enc.write_image(&wide, 64, 32, image::ExtendedColorType::Rgb8).unwrap();
        let p = Picture::open(&file("turned.jpg", &jpg)).unwrap();
        assert_eq!(p.size, (32.0, 64.0));
        let pix = p.draw(all(&p), 32, 64, false).unwrap();
        assert!(at(&pix, 16, 8)[0] > 180 && at(&pix, 16, 56)[2] > 180, "red on top, blue at the bottom");

        let red = RgbaImage::from_pixel(8, 8, image::Rgba([200, 60, 50, 255]));
        let p3 = ColorProfile::new_display_p3().encode().unwrap();
        let p = Picture::open(&file("p3.png", &png(&red, Some(p3)))).unwrap();
        let [r, g, b, a] = at(&p.draw(all(&p), 8, 8, false).unwrap(), 4, 4);
        assert!(r > 212 && g < 52 && b < 45 && a == 255, "the same red is a higher number in sRGB: {r} {g} {b}");
    }

    #[test]
    fn enlarges_smooth_or_hard() {
        let two = RgbaImage::from_fn(2, 1, |x, _| image::Rgba([x as u8 * 255, 0, 0, 255]));
        let p = Picture::open(&file("two.png", &png(&two, None))).unwrap();
        let reds = |hard| p.draw(all(&p), 20, 10, hard).unwrap().pixels()[..20].iter().map(|c| c.red()).collect::<Vec<_>>();
        assert_eq!(reds(true), [[0; 10], [255; 10]].concat());
        assert!(reds(false).iter().any(|r| (50..200).contains(r)));
        // half transparent stays half transparent, without a dark rim
        let half = RgbaImage::from_pixel(10, 10, image::Rgba([255, 255, 255, 128]));
        let p = Picture::open(&file("half.png", &png(&half, None))).unwrap();
        assert_eq!(at(&p.draw(all(&p), 25, 25, false).unwrap(), 12, 12), [128; 4]);
    }

    #[test]
    fn draws_svg_at_the_size_it_is_shown() {
        crate::fonts::init().unwrap();
        let svg = |inner: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#ff0000"/>{inner}</svg>"##);
        let p = Picture::open(&file("a.svg", svg("").as_bytes())).unwrap();
        assert_eq!((p.size, p.is_svg()), ((20.0, 10.0), true));
        let pix = p.draw(all(&p), 2000, 1000, false).unwrap();
        assert_eq!((at(&pix, 999, 500), at(&pix, 1000, 500)), ([255, 0, 0, 255], [0; 4])); // a sharp edge, 100 times larger
        assert_eq!(at(&p.draw(R::new(5.0, 0.0, 10.0, 10.0), 100, 100, false).unwrap(), 49, 50), [255, 0, 0, 255]);

        let text = |font: &str| svg(&format!(r#"<text x="11" y="8" font-size="8" fill="white" font-family="{font}">M</text>"#));
        for (font, missing) in [("JetBrains Mono", vec![]), ("Inter", vec![]), ("No Such Font, Inter", vec!["No Such Font".to_string()])] {
            let p = Picture::open(&file("t.svg", text(font).as_bytes())).unwrap();
            assert_eq!(p.missing_fonts, missing);
            let pix = p.draw(R::new(10.0, 0.0, 10.0, 10.0), 100, 100, false).unwrap();
            assert!(pix.pixels().iter().filter(|c| c.red() > 200).count() > 300, "{font}: the text is drawn");
        }
    }

    #[test]
    fn says_what_is_wrong_with_a_file() {
        let wrong = |name: &str, data: &[u8]| Picture::open(&file(name, data)).and_then(|p| p.verify()).unwrap_err();
        assert!(wrong("text.png", b"hello").contains("text.png: not a PNG, JPG, WebP or SVG picture"));
        assert!(wrong("photo.heic", b"\0\0\0\x18ftypheic").contains("save others, like HEIC or AVIF, as PNG or JPG"));
        assert!(wrong("x.svg", b"<svg").contains("x.svg: "));
        // the start is fine and the end is missing: only reading all of it finds that
        let data = png(&colors(), None);
        let half = file("half-a-file.png", &data[..data.len() / 2]);
        let p = Picture::open(&half).unwrap();
        assert!(p.verify().unwrap_err().contains("half-a-file.png"));
        assert!(p.draw(all(&p), 40, 30, false).is_err());
        assert!(Picture::open(Path::new("no/such.png")).unwrap_err().contains("no/such.png"));
    }
}
