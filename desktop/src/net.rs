//! Images: GPUI asks for a URL, couch's image cache answers (the same disk
//! cache, DoH and headers the engine uses everywhere).
use gpui::http_client::{http, AsyncBody, HttpClient, Response, Url};
use std::sync::Arc;

pub struct CouchHttp {
    core: couch::core::CoreRef,
}

impl CouchHttp {
    pub fn new(core: couch::core::CoreRef) -> Arc<Self> {
        Arc::new(Self { core })
    }
}

impl HttpClient for CouchHttp {
    fn user_agent(&self) -> Option<&http::HeaderValue> {
        None
    }
    fn proxy(&self) -> Option<&Url> {
        None
    }
    fn send(&self, req: http::Request<AsyncBody>) -> futures::future::BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let asked = req.uri().to_string();
        let (url, fit) = split_fit(&asked);
        let core = self.core.clone();
        let core2 = self.core.clone();
        Box::pin(async move {
            // cut down to size before: that one, as it is
            if fit.is_some() {
                let (core, asked) = (core2.clone(), asked.clone());
                if let Ok(Some((bytes, ct))) = couch::rt::spawn(async move { couch::images::small(&core, &asked).await }).await {
                    return Ok(Response::builder().status(200).header("content-type", ct).body(AsyncBody::from(bytes))?);
                }
            }
            let got = couch::rt::spawn(async move {
                match couch::images::load(&core, &url).await {
                    Ok(x) => Ok(x),
                    // metahub has no logo for it: TMDB often does
                    Err(e) => match metahub_logo_imdb(&url) {
                        Some(imdb) => match couch::integrations::tmdb::logo_for_imdb(&core, &imdb).await {
                            Some(u) => couch::images::load(&core, &u).await.map_err(|e| e.to_string()),
                            None => Err(e.to_string()),
                        },
                        None => Err(e.to_string()),
                    },
                }
            })
            .await?
            .map_err(anyhow::Error::msg)?;
            let (mut bytes, mut ct) = got;
            if let Some((w, k)) = fit {
                // GPUI samples a picture with no mip levels, so a big picture drawn
                // small shimmers on its edges: shrink it here, properly, once
                // (a few at a time: a page of three hundred posters unpacked three hundred big pictures at
                // once, which took gigabytes and every core)
                let _turn = turns().acquire().await;
                if let Ok(Some(cut)) = couch::rt::spawn_blocking({
                    let b = bytes.clone();
                    move || shrink(&b, w, k)
                })
                .await
                {
                    ct = couch::images::sniff(&cut);
                    bytes = cut;
                    let keep = bytes.clone();
                    couch::rt::spawn(async move { couch::images::keep_small(&core2, &asked, &keep).await });
                }
            }
            Ok(Response::builder().status(200).header("content-type", ct).body(AsyncBody::from(bytes))?)
        })
    }
}

/// how many pictures are cut down at the same time
fn turns() -> &'static tokio::sync::Semaphore {
    static T: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    T.get_or_init(|| tokio::sync::Semaphore::new(std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(2, 6)))
}

const FIT: &str = "couchimg=";

/// A picture URL that comes back no wider than `w` logical pixels (on this
/// screen's scale), scaled down with a good filter.
pub fn fit(url: &str, w: f32) -> String {
    tag(url, w, 'f')
}

/// A title logo: like `fit`, with the empty space on its left, above and under
/// it cut away, so it lines up with the text beside and below it.
pub fn logo(url: &str, w: f32) -> String {
    tag(url, w, 't')
}

/// A title logo standing in the bottom left corner of a box `w` by `h` (whatever its shape, its edge lines
/// up with the words under it).
pub fn logo_in(url: &str, w: f32, h: f32) -> String {
    let s = crate::ui::scale();
    let code = (w * s).ceil() * 1000. + (h * s).ceil().min(999.);
    tag(url, code / s, 'l')
}

/// A profile picture: a circle `w` across whose edge fades out softly.
pub fn face(url: &str, w: f32) -> String {
    tag(url, w, 'a')
}

/// the picture's own address, without what `fit` and the others add
pub fn bare(url: &str) -> String {
    split_fit(url).0
}

fn tag(url: &str, w: f32, k: char) -> String {
    let px = (w * crate::ui::scale()).ceil() as u32;
    if url.starts_with("data:") || url.ends_with(".svg") || px == 0 {
        return url.to_string();
    }
    format!("{url}{}{FIT}{k}{px}", if url.contains('?') { '&' } else { '?' })
}

/// A face in a row of faces with the next one overlapping its left side: a
/// crescent is cut out (with a little gap) so the next face sits in it.
pub fn face_cut(url: &str, w: f32) -> String {
    tag(url, w, 'c')
}

fn face_cut_png(bytes: &[u8], w: u32) -> Option<Vec<u8>> {
    let png = face_png(bytes, w)?;
    let mut px = image::load_from_memory(&png).ok()?.to_rgba8();
    let r = px.width() as f32 / 2.;
    // the next face: same size, its centre 0.72 of a width to the left
    let (nx, ny) = (r - 0.72 * px.width() as f32, r);
    let cut = r * 1.12;
    let soft = (r * 0.06).max(1.);
    for (x, y, p) in px.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - nx).powi(2) + (y as f32 + 0.5 - ny).powi(2)).sqrt();
        let t = ((d - cut) / soft).clamp(0., 1.);
        p[3] = (p[3] as f32 * t * t * (3. - 2. * t)).round() as u8;
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(px).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}

/// (the real url, max width, what to do: 'f' fit, 't' trim a logo, 'a' a face)
fn split_fit(url: &str) -> (String, Option<(u32, char)>) {
    let Some(i) = url.rfind(FIT) else { return (url.to_string(), None) };
    let v = &url[i + FIT.len()..];
    let k = v.chars().next().unwrap_or('f');
    let w = v.get(1..).and_then(|n| n.parse().ok());
    (url[..i - 1].to_string(), w.map(|w| (w, k)))
}

fn face_png(bytes: &[u8], w: u32) -> Option<Vec<u8>> {
    let im = image::load_from_memory(bytes).ok()?;
    let side = im.width().min(im.height()).max(1);
    let sq = im.crop_imm((im.width() - side) / 2, (im.height() - side) / 2, side, side);
    let w = w.clamp(8, 512);
    let mut px = sq.resize_exact(w, w, image::imageops::FilterType::CatmullRom).to_rgba8();
    let r = w as f32 / 2.;
    // a soft rim: the outer ~14% of the radius fades to nothing
    let feather = (r * 0.14).max(1.5);
    for (x, y, p) in px.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
        let t = ((r - d) / feather).clamp(0., 1.);
        let a = t * t * (3. - 2. * t);
        p[3] = (p[3] as f32 * a).round() as u8;
    }
    let mut out = Vec::new();
    let enc = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
    image::DynamicImage::ImageRgba8(px).write_with_encoder(enc).ok()?;
    Some(out)
}

fn shrink(bytes: &[u8], w: u32, k: char) -> Option<Vec<u8>> {
    if k == 'a' {
        return face_png(bytes, w);
    }
    if k == 'c' {
        return face_cut_png(bytes, w);
    }
    let (w, boxed) = if k == 'l' { (w / 1000, Some(w % 1000)) } else { (w, None) };
    let trim = k == 't' || k == 'l';
    let mut im = image::load_from_memory(bytes).ok()?;
    let mut changed = false;
    if trim {
        let rgba = im.to_rgba8();
        let (iw, ih) = rgba.dimensions();
        let solid = |x: u32, y: u32| rgba.get_pixel(x, y)[3] > 12;
        let left = (0..iw).find(|&x| (0..ih).any(|y| solid(x, y))).unwrap_or(0);
        let top = (0..ih).find(|&y| (0..iw).any(|x| solid(x, y))).unwrap_or(0);
        let bottom = (0..ih).rev().find(|&y| (0..iw).any(|x| solid(x, y))).map_or(ih, |y| y + 1).max(top + 1);
        let right = if boxed.is_some() { (0..iw).rev().find(|&x| (0..ih).any(|y| solid(x, y))).map_or(iw, |x| x + 1).max(left + 1) } else { iw };
        if left > 0 || top > 0 || bottom < ih || right < iw {
            im = im.crop_imm(left, top, right - left, bottom - top);
            changed = true;
        }
    }
    // a title logo that's (nearly) all black would vanish on couch's dark
    // pictures: its black parts turn white, colours stay
    if trim {
        let mut rgba = im.to_rgba8();
        let dark = |p: &image::Rgba<u8>| {
            let (r, g, b) = (p[0] as f32 / 255., p[1] as f32 / 255., p[2] as f32 / 255.);
            0.299 * r + 0.587 * g + 0.114 * b < 0.3 && r.max(g).max(b) - r.min(g).min(b) < 0.2
        };
        let (mut n, mut d) = (0u64, 0u64);
        for p in rgba.pixels() {
            if p[3] > 128 {
                n += 1;
                if dark(p) {
                    d += 1;
                }
            }
        }
        if n > 0 && d as f64 / n as f64 > 0.55 {
            for p in rgba.pixels_mut() {
                if p[3] > 0 && dark(p) {
                    // dark grey stays a little grey (keeps outlines and shading)
                    let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.;
                    let v = (255. * (1. - l * 0.6)) as u8;
                    p[0] = v;
                    p[1] = v;
                    p[2] = v;
                }
            }
            im = image::DynamicImage::ImageRgba8(rgba);
            changed = true;
        }
    }
    if let Some(h) = boxed.filter(|h| *h > 0) {
        let k = (w as f32 / im.width() as f32).min(h as f32 / im.height() as f32);
        let (tw, th) = (((im.width() as f32 * k) as u32).max(1), ((im.height() as f32 * k) as u32).max(1));
        let small = im.resize_exact(tw, th, image::imageops::FilterType::CatmullRom).to_rgba8();
        let mut out = image::RgbaImage::new(w, h);
        image::imageops::replace(&mut out, &small, 0, (h - th.min(h)) as i64);
        im = image::DynamicImage::ImageRgba8(out);
        changed = true;
    } else if im.width() > w + w / 8 {
        let h = ((im.height() as u64 * w as u64) / im.width() as u64).max(1) as u32;
        im = im.resize_exact(w, h, image::imageops::FilterType::CatmullRom);
        changed = true;
    }
    if !changed {
        return None;
    }
    let mut out = Vec::new();
    // nothing see-through in it: a fifth of the size, and quicker to open again
    if !im.color().has_alpha() {
        im.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 94)).ok()?;
        return Some(out);
    }
    let enc = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
    im.write_with_encoder(enc).ok()?;
    Some(out)
}

/// "https://images.metahub.space/logo/medium/tt123/img" → "tt123"
fn metahub_logo_imdb(url: &str) -> Option<String> {
    let rest = url.split("images.metahub.space/logo/").nth(1)?;
    rest.split('/').find(|p| p.starts_with("tt")).map(String::from)
}
