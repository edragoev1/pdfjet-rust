//! An SVG drawn on a page, and the SVG of an image element, read once and a
//! copy of it scaled for each width it is drawn at. An image element's SVG
//! is read without its text; an SVG read with its text (SvgImage::new_with_text, as pdfjet.com's
//! Markdown to PDF reads it) has it drawn in a regular font and a bold one.

use crate::draw::{Drawing, El};
use crate::fastfloat::{NOT_WRITABLE, append_float32, append_precise, format_float32, is_writable};
use crate::font::{FontId, f};
use crate::page::{BUTT, MITER_JOIN, PageRef};
use crate::pdf::{PageId, Pdf};
use crate::svg_gradient::bounds;
use crate::svg_image::{
    Clip, NONE, SVG_MITER_LIMIT, SvgImage, SvgPath, SvgText, dash_phase, decode_svg, run_clips, runes_of,
};
use crate::svg_path_data::PathOp;

pub fn draw_svg_element(
    pdf: &mut Pdf,
    page: PageId,
    e: El,
    alt: &str,
    element_width: f64,
    data: &str,
    d: &mut Drawing,
) -> Result<(), String> {
    // Read once, as it is, and a copy of it scaled to the width of each
    // element that shows it, drawn and let go: read again for each width,
    // and each kept, a document of many widths read the SVG again and again
    // and kept every reading
    if !d.svgs.contains_key(data) {
        let text = decode_svg(&crate::base64::base64_bytes(data))?;
        d.svgs.insert(data.to_string(), SvgImage::new(&text)?);
    }
    let mut svg = d.svgs[data].deep_clone();
    if element_width > 0.0 && svg.width() > 0.0 {
        let w = svg.width();
        svg.scale_by(f(element_width / w));
    }
    let language = pdf.language.clone();
    svg.set_location(e.num("x"), e.num("y"));
    draw_svg_on(&mut pdf.page(page), &svg, alt, &language, None, None)
}

/// An SVG drawn with its fonts, as pdfjet.com's Markdown to PDF
/// draws an SVG read with its text: the text in the regular font, and a
/// weight of 600 or more in the bold one
pub fn draw_svg_with_fonts(
    pdf: &mut Pdf,
    page: PageId,
    image: &SvgImage,
    alt: &str,
    regular: FontId,
    bold: FontId,
) -> Result<(), String> {
    let language = pdf.language.clone();
    draw_svg_on(&mut pdf.page(page), image, alt, &language, Some(regular), Some(bold))
}

/// DrawOn: a figure of the description, its paths in the language of the
/// PDF (the language given); its text, of an image read with text, in the
/// font, every run of a weight of 600 or more in the bold font when given.
/// An image with text and no font is refused.
pub fn draw_svg_on(
    p: &mut PageRef,
    image: &SvgImage,
    alt: &str,
    language: &str,
    font: Option<FontId>,
    bold_font: Option<FontId>,
) -> Result<(), String> {
    draw_svg_in_fonts(p, image, alt, language, font, bold_font, None)
}

/// The italic, bold italic and monospace fonts of a Markdown document, for
/// the text of its SVGs, as Go's setMarkdownFonts
#[derive(Clone, Copy)]
pub(crate) struct MarkdownFonts {
    pub italic: FontId,
    pub bold_italic: FontId,
    pub mono: FontId,
}

/// draw_svg_on, the text of the SVG in the style it asks for when the
/// fonts of a Markdown document are given: the code font for a monospace
/// family, bold italic, italic, bold for a weight of 600 or more, as Go's
/// fontOf; with the regular and bold ones alone, all of it was upright
/// and proportional, where Go's was not (markdown_pdf.sh, 13 December 2026)
pub(crate) fn draw_svg_in_fonts(
    p: &mut PageRef,
    image: &SvgImage,
    alt: &str,
    language: &str,
    font: Option<FontId>,
    bold_font: Option<FontId>,
    markdown: Option<MarkdownFonts>,
) -> Result<(), String> {
    p.add_bdc("Figure", "", "", alt);
    let paths = image.chosen_paths(language);
    for text in image.texts_of(&paths) {
        let Some(font) = font else {
            return Err("The text of an SVG needs a font.".into());
        };
        let mut text = text.borrow_mut();
        text.choose();
        // The font of each run: of the fonts given, the code font for a
        // monospace family, the bold italic or italic one for italic text,
        // the bold one for a weight of 600 or more, else the font
        for run in &mut text.runs {
            let bold = run.weight >= 600.0;
            run.font = Some(match (markdown, bold_font) {
                (Some(m), _) if run.family == crate::svg_image::BUNDLED_MONO => m.mono,
                (Some(m), _) if run.italic && bold => m.bold_italic,
                (Some(m), _) if run.italic => m.italic,
                (_, Some(b)) if bold => b,
                _ => font,
            });
        }
        text.place(p.fonts);
    }
    let reset =
        p.page.stroke_dash_pattern != "[] 0" || p.page.line_cap_style != BUTT || p.page.line_join_style != MITER_JOIN;
    if reset {
        p.save_graphics_state();
        p.set_default_stroke_dash_pattern();
        p.set_line_cap_style(BUTT);
        p.set_line_join_style(MITER_JOIN);
    }
    let miter = paths.iter().any(|path| match &path.text {
        Some(text) => text
            .borrow()
            .runs
            .iter()
            .any(|run| run.stroke != NONE && run.line_join == MITER_JOIN && run.miter_limit == SVG_MITER_LIMIT),
        None => path.stroke != NONE && path.line_join == MITER_JOIN && path.miter_limit == SVG_MITER_LIMIT,
    });
    if miter {
        p.save_graphics_state();
        p.float(SVG_MITER_LIMIT);
        p.s(" M\n");
    }
    let clip = image.overflows(&paths, p.height());
    if clip {
        p.save_graphics_state();
        p.clip_rect(image.x, image.y, image.width(), image.height());
    }
    for path in &paths {
        match &path.text {
            Some(text) => draw_text(p, image, &text.borrow(), &path.clips),
            None => draw_path(p, image, path),
        }
    }
    if clip {
        p.restore_graphics_state();
    }
    if miter {
        p.restore_graphics_state();
    }
    if reset {
        p.restore_graphics_state();
    }
    p.set_figure_bounding_box(image.x, image.y, image.width(), image.height());
    p.add_emc();
    Ok(())
}

fn draw_path(p: &mut PageRef, image: &SvgImage, path: &SvgPath) {
    let fill = path.fill != NONE;
    let stroke = path.stroke != NONE;
    if path.operations.is_empty() || (!fill && !stroke) || !image.is_writable(path, p.height()) {
        return;
    }
    let alpha = (fill && path.fill_alpha < 1.0) || (stroke && path.stroke_alpha < 1.0);
    let line_cap = stroke && path.line_cap != BUTT;
    let line_join = stroke && path.line_join != MITER_JOIN;
    let miter = stroke && path.line_join == MITER_JOIN && path.miter_limit != SVG_MITER_LIMIT;
    let dash = stroke && path.dash_array.is_some();
    let state = alpha || line_cap || line_join || miter || dash || !path.clips.is_empty();
    if state {
        p.save_graphics_state();
        clip_to(p, image, &path.clips);
        if dash {
            p.s("[");
            for (i, &l) in path.dash_array.as_ref().unwrap().iter().enumerate() {
                if i > 0 {
                    p.s(" ");
                }
                p.float(l);
            }
            p.s("] ");
            p.float(dash_phase(path));
            p.s(" d\n");
        }
        if alpha {
            p.set_alphas(path.stroke_alpha, path.fill_alpha);
        }
        if line_cap {
            p.set_line_cap_style(path.line_cap);
        }
        if line_join {
            p.set_line_join_style(path.line_join);
        }
        if miter {
            p.float(path.miter_limit);
            p.s(" M\n");
        }
    }
    for pass in 0..2 {
        let stroke_pass = (pass == 0) == path.stroke_first;
        if !stroke_pass && fill && path.gradient.is_some() {
            fill_gradient(p, image, path);
        } else if !stroke_pass && fill {
            p.set_brush_color(path.fill);
            append_operations(p, image, &path.operations, false);
            p.s(if path.even_odd { "f*\n" } else { "f\n" });
        }
        if stroke_pass && stroke {
            p.set_pen_color(path.stroke);
            p.set_pen_width(path.stroke_width);
            append_operations(p, image, &path.operations, true);
            p.stroke_path();
        }
    }
    if state {
        p.restore_graphics_state();
    }
}

/// fillGradient: the path filled with its gradient, the shading painted
/// inside the path as a clip, in the space of the gradient's coordinates,
/// which the matrix takes to the image's and cm to the page's; a fade, the
/// shading of the opacities of the stops painted the same, is the soft mask
/// of the fill
fn fill_gradient(p: &mut PageRef, image: &SvgImage, path: &SvgPath) {
    let Some(gradient) = &path.gradient else { return };
    let m = gradient.matrix;
    let height = p.height();
    let values = [f(m[0]), f(-m[1]), f(m[2]), f(-m[3]), f(m[4] + image.x), f(height - image.y - m[5])];
    let mut cm = String::with_capacity(96);
    for (i, &v) in values.iter().enumerate() {
        if !is_writable(v) {
            p.core.fail(NOT_WRITABLE);
            return;
        }
        if i < 4 {
            append_precise(&mut cm, v);
        } else {
            append_float32(&mut cm, v);
        }
        if i < 5 {
            cm.push(' ');
        }
    }
    cm.push_str(" cm\n");
    p.save_graphics_state();
    if let Some(mask) = &gradient.mask
        && let Some((x0, y0, x1, y1)) = bounds(&path.operations)
    {
        let bbox = [
            f((x0 + image.x).floor()),
            f((height - image.y - y1).floor()),
            f((x1 + image.x).ceil()),
            f((height - image.y - y0).ceil()),
        ]
        .map(format_float32)
        .join(" ");
        let n = p.core.soft_mask_number(mask, &format!("{cm}/Sh1 sh\n"), &bbox);
        p.s("/SM");
        p.integer(n);
        p.s(" gs\n");
    }
    append_operations(p, image, &path.operations, false);
    p.s(if path.even_odd { "W*\nn\n" } else { "W\nn\n" });
    p.s(&cm);
    let n = p.core.shading_number(&gradient.shading);
    p.s("/Sh");
    p.integer(n);
    p.s(" sh\n");
    p.restore_graphics_state();
}

/// clip: the clip paths, each a path of shapes or the glyphs of its texts
fn clip_to(p: &mut PageRef, image: &SvgImage, clips: &[Clip]) {
    for clip in clips {
        let c = clip.borrow();
        if !c.parts.is_empty() {
            p.begin_svg_clip_text();
            let height = p.height();
            for part in &c.parts {
                let part = part.borrow();
                let text = part.text.as_ref().expect("a text of the clip path").borrow();
                for run in &text.runs {
                    if run_clips(run) {
                        let tm = image.text_matrix(&text, run, height);
                        p.add_svg_clip_text(
                            run.font.expect("a font for the text"),
                            run.font_size,
                            &runes_of(&run.text),
                            &tm,
                        );
                    }
                }
            }
            p.end_text();
            continue;
        }
        append_operations(p, image, &c.operations, true);
        p.s(if c.even_odd { "W*\nn\n" } else { "W\nn\n" });
    }
}

/// drawText: each run of the text, filled and stroked as its paint-order
/// says, in the text matrix of its place, as drawText
fn draw_text(p: &mut PageRef, image: &SvgImage, text: &SvgText, clips: &[Clip]) {
    let m = &text.matrix;
    let scale = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    for run in &text.runs {
        if run.text.is_empty() || run.font_size.is_nan() || run.font_size <= 0.0 {
            continue;
        }
        let str = runes_of(&run.text);
        let tm = image.text_matrix(text, run, p.height());
        let writable = image.clips_are_writable(clips, p.height())
            && is_writable(run.font_size)
            && tm.iter().all(|&v| is_writable(v));
        let stroke_width = f(run.stroke_width * scale);
        let fill = run.fill != NONE && run.fill_alpha > 0.0;
        let stroke = run.stroke != NONE && run.stroke_alpha > 0.0 && stroke_width > 0.0 && is_writable(stroke_width);
        if !writable || (!fill && !stroke) {
            continue;
        }
        let alpha = (fill && run.fill_alpha < 1.0) || (stroke && run.stroke_alpha < 1.0);
        let line_join = stroke && run.line_join != MITER_JOIN;
        let miter = stroke && run.line_join == MITER_JOIN && run.miter_limit != SVG_MITER_LIMIT;
        let state = alpha || line_join || miter || !clips.is_empty();
        if state {
            p.save_graphics_state();
            clip_to(p, image, clips);
            if alpha {
                p.set_alphas(run.stroke_alpha, run.fill_alpha);
            }
            if line_join {
                p.set_line_join_style(run.line_join);
            }
            if miter {
                p.float(run.miter_limit);
                p.s(" M\n");
            }
        }
        let font = run.font.expect("a font for the text");
        for pass in 0..2 {
            let stroke_pass = (pass == 0) == run.stroke_first;
            if stroke_pass && stroke {
                p.set_pen_color(run.stroke);
                p.set_pen_width(stroke_width);
                p.draw_svg_text(font, run.font_size, &str, &tm, 1);
            } else if !stroke_pass && fill {
                p.set_brush_color(run.fill);
                p.draw_svg_text(font, run.font_size, &str, &tm, 0);
            }
        }
        if state {
            p.restore_graphics_state();
        }
    }
}

fn append_operations(p: &mut PageRef, image: &SvgImage, ops: &[PathOp], close: bool) {
    let x = |v: f64| f(v + image.x);
    let y = |v: f64| f(v + image.y);
    for op in ops {
        match op.cmd {
            'M' => p.move_to(x(op.x), y(op.y)),
            'L' => p.line_to(x(op.x), y(op.y)),
            'C' => p.curve_to(x(op.x1), y(op.y1), x(op.x2), y(op.y2), x(op.x), y(op.y)),
            'Z' if close => p.s("h\n"),
            _ => {}
        }
    }
}
