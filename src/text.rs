//! Short, single-line captions. Shape and rasterize each one once at its
//! final pixel size. Drawing then samples whole texels without filtering.
use crate::strings::Language;
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source},
    shape::ShapeContext,
    zeno::{Format, Vector},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Medium,
    Bold,
}

// One plump, round hand writes every language. Characters that Korean,
// Japanese and Chinese share still take the form each reader expects.
fn font(language: Language, weight: Weight) -> FontRef<'static> {
    macro_rules! cuts {
        ($region:literal) => {
            match weight {
                Weight::Medium => {
                    include_bytes!(concat!("../assets/fonts/MiguRound", $region, "-Medium.otf"))
                        .as_slice()
                }
                Weight::Bold => {
                    include_bytes!(concat!("../assets/fonts/MiguRound", $region, "-Bold.otf"))
                }
            }
        };
    }
    let data = match language {
        Language::Korean | Language::English => cuts!("KR"),
        Language::Japanese => cuts!("JP"),
        Language::Chinese => cuts!("SC"),
    };
    FontRef::from_index(data, 0).expect("embedded font")
}

/// Coverage of one line. `baseline` is measured down from the top row.
pub struct Line {
    pub width: u32,
    pub height: u32,
    pub baseline: i32,
    pub pixels: Vec<u8>,
}

pub fn line(language: Language, weight: Weight, size: f32, text: &str) -> Line {
    let font = font(language, weight);
    let mut shape = ShapeContext::new();
    let mut scale = ScaleContext::new();
    let mut shaper = shape.builder(font).size(size).build();
    shaper.add_str(text);
    let mut scaler = scale.builder(font).size(size).hint(false).build();
    let mut glyphs = vec![];
    let mut pen = 0.;
    shaper.shape_with(|cluster| {
        for g in cluster.glyphs {
            let x = pen + g.x;
            let image = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(x.fract(), 0.))
                .render(&mut scaler, g.id);
            if let Some(image) = image.filter(|i| i.placement.width > 0) {
                glyphs.push((x.trunc() as i32 + image.placement.left, image));
            }
            pen += g.advance;
        }
    });
    let left = glyphs.iter().map(|(x, _)| *x).min().unwrap_or(0).min(0);
    let right = glyphs
        .iter()
        .map(|(x, g)| x + g.placement.width as i32)
        .fold(pen.ceil() as i32, i32::max);
    let top = glyphs.iter().map(|(_, g)| g.placement.top).max();
    let top = top.unwrap_or(0);
    let bottom = glyphs
        .iter()
        .map(|(_, g)| g.placement.top - g.placement.height as i32)
        .min()
        .unwrap_or(0);
    let (width, height) = ((right - left).max(1) as u32, (top - bottom).max(1) as u32);
    let mut pixels = vec![0_u8; (width * height) as usize];
    for (x, g) in glyphs {
        let w = g.placement.width as usize;
        let start = (top - g.placement.top) as usize * width as usize + (x - left) as usize;
        for (row, src) in g.data.chunks_exact(w).enumerate() {
            let dst = &mut pixels[start + row * width as usize..][..w];
            for (d, s) in dst.iter_mut().zip(src) {
                *d = d.saturating_add(*s);
            }
        }
    }
    Line {
        width,
        height,
        baseline: top,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_caption_has_glyphs_in_its_embedded_font() {
        for language in Language::ALL {
            let strings = language.strings();
            let mut lines = vec![];
            for (title, body) in strings.steps {
                lines.extend([(Weight::Bold, title), (Weight::Medium, body)]);
            }
            lines.extend([
                (Weight::Medium, strings.reset_size),
                (Weight::Bold, "0123456789%"),
                (Weight::Medium, "0123456789%"),
            ]);
            for (weight, text) in lines {
                let map = font(language, weight).charmap();
                for c in text.chars() {
                    assert_ne!(map.map(c), 0, "{language:?} {c:?}. Run tools/fonts.py");
                }
                let line = line(language, weight, 34., text);
                assert!(line.pixels.contains(&255), "{text}");
                assert!(line.width > 60 && line.height < 60, "{text}");
            }
        }
    }
}
