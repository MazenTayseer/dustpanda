//! The apps' own icons, read from their bundles on another thread. An app whose icon can't
//! be read keeps the letter tile (`paint_tile`).

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Icons are kept this large: twice the largest tile, for sharp screens.
const SIDE: usize = 64;

/// The largest icon file read. A real one is a few megabytes at most.
const MAX_FILE: u64 = 32 * 1024 * 1024;

type Read = (PathBuf, ColorImage);

/// The icons read so far, by app bundle.
#[derive(Default)]
pub struct Icons {
    /// Every bundle asked for; its icon once it is read.
    known: HashMap<PathBuf, Option<TextureHandle>>,
    channel: Option<(Sender<Read>, Receiver<Read>)>,
}

impl Icons {
    /// The icon of the app at `bundle`, once it is read.
    pub fn of(&self, bundle: &Path) -> Option<&TextureHandle> {
        self.known.get(bundle)?.as_ref()
    }

    /// Reads the icons of the `bundles` not asked for before. Never waits for them.
    pub fn load(&mut self, ctx: &Context, bundles: impl Iterator<Item = PathBuf>) {
        let new: Vec<PathBuf> = bundles
            .filter(|bundle| !self.known.contains_key(bundle))
            .collect();
        if new.is_empty() {
            return;
        }
        self.known
            .extend(new.iter().map(|bundle| (bundle.clone(), None)));
        let (send, _) = self.channel.get_or_insert_with(channel);
        let (send, ctx) = (send.clone(), ctx.clone());
        std::thread::spawn(move || {
            for bundle in new {
                if let Some(icon) = read(&bundle)
                    && send.send((bundle, icon)).is_ok()
                {
                    ctx.request_repaint();
                }
            }
        });
    }

    /// Picks up the icons read since the last frame.
    pub fn poll(&mut self, ctx: &Context) {
        let Some((_, read)) = &self.channel else {
            return;
        };
        for (bundle, image) in read.try_iter() {
            let texture = ctx.load_texture("app icon", image, TextureOptions::LINEAR);
            self.known.insert(bundle, Some(texture));
        }
    }
}

/// The icon an app's Info.plist names.
fn read(bundle: &Path) -> Option<ColorImage> {
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let name = info.as_dictionary()?.get("CFBundleIconFile")?.as_string()?;
    // A file name, never a way out of the bundle.
    let name = Path::new(name).file_name()?;
    let mut file = bundle.join("Contents/Resources").join(name);
    if file.extension().is_none_or(|e| e != "icns") {
        let mut name = name.to_os_string();
        name.push(".icns");
        file.set_file_name(name);
    }
    if std::fs::metadata(&file).ok()?.len() > MAX_FILE {
        return None;
    }
    let icns = std::fs::read(&file).ok()?;
    let icon = eframe::icon_data::from_png_bytes(png_in(&icns)?).ok()?;
    shrink(&icon.rgba, icon.width as usize, icon.height as usize)
}

/// The picture in an `.icns` file closest to `SIDE` from above. The file is a header, then
/// pictures: each a 4-letter type, its length (these 8 bytes included) and its data.
fn png_in(icns: &[u8]) -> Option<&[u8]> {
    // 64, 128, 256, 512 and 1024 pixels wide; some sizes have two names.
    const TYPES: [&[u8; 4]; 7] = [
        b"ic12", b"ic07", b"ic13", b"ic08", b"ic14", b"ic09", b"ic10",
    ];
    let mut rest = icns.strip_prefix(b"icns")?.get(4..)?;
    let mut best: Option<(usize, &[u8])> = None;
    while let Some((header, _)) = rest.split_first_chunk::<8>() {
        let (kind, length) = header.split_at(4);
        let length = u32::from_be_bytes(length.try_into().ok()?) as usize;
        let Some(data) = rest.get(8..length) else {
            break;
        };
        // Older files hold JPEG 2000 under the same names.
        if data.starts_with(b"\x89PNG")
            && let Some(rank) = TYPES.iter().position(|t| t.as_slice() == kind)
            && best.is_none_or(|(other, _)| rank < other)
        {
            best = Some((rank, data));
        }
        rest = &rest[length..];
    }
    best.map(|(_, data)| data)
}

/// A picture at most `SIDE` wide, each pixel the average of those it stands for.
fn shrink(rgba: &[u8], width: usize, height: usize) -> Option<ColorImage> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let size = [width.min(SIDE), height.min(SIDE)];
    let mut small = Vec::with_capacity(size[0] * size[1] * 4);
    for y in 0..size[1] {
        let rows = y * height / size[1]..(y + 1) * height / size[1];
        for x in 0..size[0] {
            let columns = x * width / size[0]..(x + 1) * width / size[0];
            // Weighed by how solid each is, so see-through edges don't darken.
            let (mut color, mut alpha, mut count) = ([0u32; 3], 0u32, 0u32);
            for row in rows.clone() {
                for column in columns.clone() {
                    let at = (row * width + column) * 4;
                    let a = u32::from(rgba[at + 3]);
                    for (sum, &channel) in color.iter_mut().zip(&rgba[at..at + 3]) {
                        *sum += u32::from(channel) * a;
                    }
                    alpha += a;
                    count += 1;
                }
            }
            small.extend(color.map(|sum| sum.checked_div(alpha).unwrap_or(0) as u8));
            small.push((alpha / count) as u8);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied(size, &small))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// An `.icns` with `pictures` in it.
    pub fn icns(pictures: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (kind, data) in pictures {
            body.extend_from_slice(*kind);
            body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
            body.extend_from_slice(data);
        }
        let mut file = b"icns".to_vec();
        file.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
        file.extend(body);
        file
    }

    #[test]
    fn the_smallest_picture_that_is_large_enough_is_used() {
        let (small, medium, large) = (b"\x89PNG32", b"\x89PNG128", b"\x89PNG512");
        let file = icns(&[(b"ic09", large), (b"ic11", small), (b"ic07", medium)]);
        assert_eq!(png_in(&file), Some(medium.as_slice()));
        // A JPEG 2000 picture is passed over.
        let file = icns(&[(b"ic07", b"\0\0\0\x0cjP"), (b"ic09", large)]);
        assert_eq!(png_in(&file), Some(large.as_slice()));
    }

    #[test]
    fn a_broken_icon_file_is_no_icon() {
        let good = icns(&[(b"ic07", b"\x89PNG128")]);
        for length in 0..good.len() {
            assert_eq!(png_in(&good[..length]), None, "cut at {length}");
        }
        // A picture that says it has no length must not be read forever.
        let mut stuck = icns(&[(b"zzzz", b"")]);
        stuck[12..16].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(png_in(&stuck), None);
    }

    #[test]
    fn a_large_picture_is_averaged_down() {
        // Left half red, right half see-through.
        let (width, height) = (256, 256);
        let rgba: Vec<u8> = (0..width * height)
            .flat_map(|i| {
                if i % width < width / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 0, 0]
                }
            })
            .collect();
        let small = shrink(&rgba, width, height).unwrap();
        assert_eq!(small.size, [SIDE, SIDE]);
        assert_eq!(small.pixels[0].to_array(), [255, 0, 0, 255]);
        assert_eq!(small.pixels[SIDE - 1].a(), 0);
    }
}
