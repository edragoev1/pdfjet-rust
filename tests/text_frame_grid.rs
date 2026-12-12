//! The lines of a TextFrame are on a grid of its main text: one empty line
//! separates two paragraphs, a heading in a larger size takes whole lines,
//! and so the rows of two frames side by side line up (11 December 2026:
//! the columns of Example_17 did not line up).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;

fn pdf() -> (Pdf, pdfjet::font::FontId) {
    let mut pdf = Pdf::new(PdfOptions::default());
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    (pdf, font)
}

fn paragraph(line: TextLine) -> Paragraph {
    let mut p = Paragraph::new();
    p.add(line);
    p
}

/// Draws the frame at each x, all at y 50, and returns the baselines of its rows.
fn baselines(pdf: &mut Pdf, frame: &mut TextFrame, xs: &[f64]) -> Vec<f64> {
    let rows: Rc<RefCell<Vec<f64>>> = Rc::default();
    let into = rows.clone();
    frame.set_listener(Some(Box::new(move |_, _, y, _| {
        let mut r = into.borrow_mut();
        if r.last() != Some(&y) {
            r.push(y);
        }
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(pdf, &mut pages, 0);
    let fonts = p.fonts;
    for &x in xs {
        frame.set_location(x, 50.0);
        frame.draw_on(fonts, Some(&mut p));
    }
    rows.borrow().clone()
}

#[test]
fn the_gap_between_paragraphs_is_one_line() {
    let (mut pdf, font) = pdf();
    let mut frame =
        TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, "one")), paragraph(TextLine::new(font, 12.0, "two"))]);
    frame.set_width(300.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let f = &pdf.fonts[font];
    let line = f.get_body_height(12.0) + f.get_line_gap(12.0);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[1] - rows[0] - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}

#[test]
fn the_lines_of_frames_side_by_side_line_up() {
    let (mut pdf, font) = pdf();
    let text = "The rows of the text are on the grid of its lines, so that the columns line up. ";
    let mut paragraphs = vec![paragraph(TextLine::new(font, 24.0, "Heading"))];
    for i in 0..6 {
        paragraphs.push(paragraph(TextLine::new(font, 12.0, &text.repeat(i % 3 + 1))));
    }
    let mut frame = TextFrame::new(paragraphs);
    frame.set_width(150.0);
    frame.set_height(200.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0, 200.0]);
    assert!(rows.len() >= 15, "{} rows", rows.len());
    let f = &pdf.fonts[font];
    let step = f.get_body_height(12.0) + f.get_line_gap(12.0);
    let first = 50.0 + f.get_ascent(12.0);
    for (i, y) in rows.iter().enumerate() {
        let lines = (y - first) / step;
        assert!(
            (lines - lines.round()).abs() <= 0.001 && lines >= -0.001,
            "row {i}: baseline {y} is {lines} lines of the grid below the first"
        );
    }
    // The heading lower than the first line of the grid, as it is taller
    assert!((rows[0] - (first + step)).abs() < 0.01, "the heading at {}", rows[0]);
}

/// A paragraph that starts with smaller inline code is one empty line below
/// the one before, as any other: its row was placed for the code and lowered
/// a whole line of the grid for the text after it (11 December 2026,
/// Example_18's list)
#[test]
fn a_paragraph_that_starts_with_code_is_one_line_below() {
    let (mut pdf, font) = pdf();
    let mut second = Paragraph::new();
    second.add(TextLine::new(font, 10.8, "code"));
    second.add_joined(TextLine::new(font, 12.0, " and text"));
    let mut frame = TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, "one")), second]);
    frame.set_width(300.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let f = &pdf.fonts[font];
    let line = f.get_body_height(12.0) + f.get_line_gap(12.0);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[1] - rows[0] - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}
