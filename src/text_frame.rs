//! Paragraphs laid out in a frame, row by row, and drawn: each paragraph's text
//! lines, of their own fonts, colors and links, broken into tokens at their
//! spaces and set in rows as wide as the frame; a token too wide broken at a
//! soft hyphen, or at a character a row fits; CJK text at the characters a
//! line may end at; a row of larger text lowered to fit it; justified rows; a
//! paragraph that does not fit carried on by the next DrawOn; a list item's
//! label, and the list and its items in the structure, computed in float32
//! so that the same input always gives the same bytes; and the listener told
//! of each line drawn (set_listener). Left out, as Markdown does not use them: a border
//! and DrawOnPages. A line spacing other than 1 is
//! PDFjet's JSON's (lineHeight), not Markdown's.
//!
//! The frame owns its paragraphs; a text line is known by its paragraph and
//! its place in it.

use crate::font::{Font, TextRun, f, string_width_fb};
use crate::line_breaking::{
    cjk_line_end, is_cjk, is_leading_vowel, soft_hyphen_break_at, split_on_whitespace, stays_with_previous,
};
use crate::markup::{runes_of, str_of};
use crate::page::PageRef;
use crate::paragraph::{Paragraph, ParagraphAlignment};
use crate::pdf::ElemId;
use crate::text_line::TextLine;
use std::rc::Rc;

/// A text line of the frame: its paragraph and its place in it
type LineRef = (usize, usize);

/// The font of a text line, its fallback font and size: what measures its
/// text, copied, not the whole line
#[derive(Clone, Copy)]
struct Measure {
    font: crate::font::FontId,
    fallback: crate::font::FontId,
    size: f64,
}

impl Measure {
    fn of(line: &TextLine) -> Measure {
        Measure { font: line.font, fallback: line.fallback_font, size: line.font_size }
    }

    /// textWidth: of the text in the text line's font, with its fallback font
    fn width(&self, fonts: &[Font], text: &[u32]) -> f64 {
        string_width_fb(fonts, self.font, self.fallback, self.size, self.size, text)
    }

    /// What the text sums to, for a text measured as it grows, a character
    /// at a time, not whole again after each: when it has no fallback font,
    /// whose width is then stringWidth's, and its font draws no ligatures
    fn run(&self, fonts: &[Font], text: &[u32]) -> Option<TextRun> {
        // A character at a time: a ligature is of the characters joined,
        // not of the runs of each, whatever the space
        let font = &fonts[self.font];
        (self.font == self.fallback && !font.ligates() && font.measures_by_runs()).then(|| font.run(text))
    }

    /// The run of the text with more after it
    fn join(&self, fonts: &[Font], run: Option<TextRun>, more: &[u32]) -> Option<TextRun> {
        run.map(|r| fonts[self.font].join_runs(r, fonts[self.font].run(more)))
    }

    /// The width of the text from its run, or measured when it has none or
    /// its run is too long to sum exactly: width's, to the bit
    fn width_of(&self, fonts: &[Font], run: Option<TextRun>, text: &[u32]) -> f64 {
        if let Some(r) = run {
            let w = fonts[self.font].run_width(r, self.size);
            if w >= 0.0 {
                return w;
            }
        }
        self.width(fonts, text)
    }
}

/// The text of a row's part, the space after it, as a line's
fn with_space(text: &[u32]) -> Vec<u32> {
    let mut t = Vec::with_capacity(text.len() + 1);
    t.extend_from_slice(text);
    t.push(0x20);
    t
}

struct RowPart {
    line: LineRef,
    text: Vec<u32>,
    x: f64,
    paragraph: usize,
    starts_paragraph: bool, // The first text of the paragraph
    ends_text_line: bool,   // The last text of the text line
}

/// Told of each line of text as the frame draws it: the line as drawn, its
/// text, font, size and color; x, the left of its first letter, and y, its
/// baseline; and the text line of the paragraphs it is a piece of, as the
/// paragraph's index and the line's in it, or None for a list's label, so
/// that a program can tell which of its text a point on the page is (hit
/// testing). The pieces of a source are drawn in the order of its text,
/// whole words, or a word cut at a soft hyphen (ending with a hyphen) or
/// where it does not fit.
///
/// Two things to know when matching the pieces with their sources: a space
/// at the start of a text line (before a bold word, say) is drawn at the
/// end of the piece before it, so it comes with the source before; and a
/// word's soft hyphens (U+00AD) where it is not broken stay in the text of
/// its piece, drawn as nothing.
pub type Listener = Box<dyn FnMut(&TextLine, f64, f64, Option<(usize, usize)>)>;

pub struct TextFrame {
    pub paragraphs: Vec<Paragraph>,
    listener: Option<Listener>,
    line_spacing: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    text_bottom: f64, // The bottom of the text drawn by the last DrawOn
    // The text line that sets the grid of the lines, found the first time
    // the frame places a row, and whether it was looked for
    grid_line: Option<LineRef>,
    grid_found: bool,
    // The main text of the paragraph a row was last opened in, found once
    // for each paragraph: counting the characters of a long text line for
    // each frame it flows into made the time grow with its square
    lead_of: Option<usize>,
    lead_main: LineRef,
    paragraph_index: usize,
    line_index: usize,
    // The tokens of the text line being drawn, shared, so that keeping
    // them while measuring copies no text; and where the token being drawn
    // goes on from, when a row took its head (a long word over many rows:
    // copying its rest for each took time that grew with the square of it)
    tokens: Option<Vec<Rc<[u32]>>>,
    token_start: usize,
    token_index: usize,
    element_paragraph: Option<usize>,
    element: Option<ElemId>,
    continued_paragraph: Option<usize>,
    in_list: bool,
    in_item: bool,
    x_text: f64,
    y_text: f64,
    row_open: bool,
    row_placed: bool,
    first_row: bool,
    row_line: Option<LineRef>,
    spacing_line: Option<LineRef>, // The text line that set nextBaseline, for rowLine
    row_tallest: Option<LineRef>,  // The tallest text line of the row drawn last
    base_line: Option<LineRef>,    // The paragraph's main text: its text line of the most characters
    next_baseline: f64,
    starts_paragraph: bool, // The next row starts a paragraph
    row_bottom: f64,        // The bottom of the last row drawn
    join_reserved: bool,
    leading_space: bool,
    row_end_space: bool,
    row: Vec<RowPart>,
}

impl TextFrame {
    pub fn new(paragraphs: Vec<Paragraph>) -> TextFrame {
        TextFrame {
            paragraphs,
            listener: None,
            line_spacing: 1.0,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            text_bottom: 0.0,
            grid_line: None,
            grid_found: false,
            lead_of: None,
            lead_main: (0, 0),
            paragraph_index: 0,
            line_index: 0,
            tokens: None,
            token_start: 0,
            token_index: 0,
            element_paragraph: None,
            element: None,
            continued_paragraph: None,
            in_list: false,
            in_item: false,
            x_text: 0.0,
            y_text: 0.0,
            row_open: false,
            row_placed: false,
            first_row: false,
            row_line: None,
            spacing_line: None,
            row_tallest: None,
            base_line: None,
            next_baseline: 0.0,
            starts_paragraph: false,
            row_bottom: 0.0,
            join_reserved: false,
            leading_space: false,
            row_end_space: false,
            row: Vec::new(),
        }
    }

    /// Sets the listener told of each line of text as it is drawn, or None
    /// for none: not of the lines draw_on(None) only measures.
    pub fn set_listener(&mut self, listener: Option<Listener>) {
        self.listener = listener;
    }

    /// Tells the listener of a line drawn, a piece of the source; not when
    /// the frame only measures (no page), as nothing is drawn then, and not
    /// of an empty piece, which draws nothing: the part a text line leaves
    /// at the end of a row when its first word goes on the next
    fn tell(&mut self, drawing: bool, line: &TextLine, source: Option<LineRef>) {
        if drawing
            && !line.text.is_empty()
            && let Some(listener) = self.listener.as_mut()
        {
            listener(line, line.x, line.y, source);
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn set_width(&mut self, w: f64) {
        self.w = f(w);
    }

    pub fn set_height(&mut self, h: f64) {
        self.h = f(h);
    }

    /// The distance of the rows, a multiple of the font's (its body and
    /// line gap); 1 unless set, as Markdown draws
    pub fn set_line_spacing(&mut self, spacing: f64) {
        self.line_spacing = f(spacing);
    }

    /// Does nothing: one empty line separates the paragraphs, as the lines
    /// of a frame are on a grid of lines of its main text, so that the lines
    /// of frames side by side line up
    #[deprecated(note = "one line separates paragraphs, so the lines of frames line up")]
    pub fn set_paragraph_gap(&mut self, _gap: f64) {}

    /// onGrid: the baseline of the first line of the grid at or below the
    /// baseline: the grid of the frame's main text, whose first baseline is
    /// its ascent below the top of the frame, and the next ones its line
    /// advance apart. A baseline within a thousandth of a line below a line
    /// of the grid is on it.
    fn on_grid(&self, fonts: &[Font], baseline: f64) -> f64 {
        let Some(lr) = self.grid_line else {
            return baseline;
        };
        let line = self.line(lr);
        let step = self.line_advance(fonts, line);
        if step.is_nan() || step <= 0.0 {
            return baseline;
        }
        let origin = f(self.y + fonts[line.font].get_ascent(line.font_size));
        let lines = f(f(f(baseline - origin) / step) - f(0.001)).ceil();
        if lines.is_nan() || lines <= 0.0 {
            return origin;
        }
        f(origin + f(lines * step))
    }

    /// The text line of the grid, found the first time: the first of the
    /// frame's text lines in the font and the size that most of its
    /// characters are in
    fn find_grid(&mut self) {
        if self.grid_found {
            return;
        }
        self.grid_found = true;
        let mut first: Vec<LineRef> = Vec::new();
        let mut counts: Vec<usize> = Vec::new();
        for (pi, paragraph) in self.paragraphs.iter().enumerate() {
            for (li, line) in paragraph.lines.iter().enumerate() {
                let i = first
                    .iter()
                    .position(|&r| {
                        let other = &self.paragraphs[r.0].lines[r.1];
                        other.font == line.font && other.font_size == line.font_size
                    })
                    .unwrap_or_else(|| {
                        first.push((pi, li));
                        counts.push(0);
                        first.len() - 1
                    });
                counts[i] += line.text.chars().count();
            }
        }
        let mut most: Option<usize> = None;
        for (i, &n) in counts.iter().enumerate() {
            if most.is_none_or(|m| n > m) {
                most = Some(n);
                self.grid_line = Some(first[i]);
            }
        }
    }

    pub fn get_text_bottom(&self) -> f64 {
        self.text_bottom
    }

    pub fn has_more_text(&self) -> bool {
        self.paragraph_index < self.paragraphs.len()
    }

    fn line(&self, r: LineRef) -> &TextLine {
        &self.paragraphs[r.0].lines[r.1]
    }

    /// DrawOn: the paragraphs from where the last DrawOn stopped, as many as
    /// fit; with no page, measured, and where it starts kept for the next
    pub fn draw_on(&mut self, fonts: &[Font], page: Option<&mut PageRef>) -> (f64, f64) {
        let measuring = page.is_none();
        self.draw(fonts, page, measuring)
    }

    /// Skip: past what fits, as DrawOn with a page goes, drawing nothing, so
    /// that the next DrawOn or Skip goes on after it. With SetHeight and
    /// HasMoreText it tells how much of the text a column of a height takes:
    /// for columns of one height, the text shared out evenly among them, the
    /// shortest height at which none is left.
    pub fn skip(&mut self, fonts: &[Font]) -> (f64, f64) {
        self.draw(fonts, None, false)
    }

    // The text drawn on the page, or with none only placed; kept, where the
    // frame started, when measured
    fn draw(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, measuring: bool) -> (f64, f64) {
        let start_paragraph = self.paragraph_index;
        let start_line = self.line_index;
        let continued = start_line > 0 || self.tokens.is_some();
        let start_tokens = if measuring { self.tokens.clone() } else { None };
        let start_token = self.token_index;
        let start_token_start = self.token_start;
        self.element_paragraph = None;
        self.element = None;
        self.continued_paragraph = if continued { Some(start_paragraph) } else { None };
        let mut bottom = self.draw_paragraphs(fonts, page.as_deref_mut());
        self.close_list(page);
        self.text_bottom = bottom;
        if self.h > 0.0 {
            bottom = f(self.y + self.h);
        }
        if measuring {
            self.paragraph_index = start_paragraph;
            self.line_index = start_line;
            self.tokens = start_tokens;
            self.token_index = start_token;
            self.token_start = start_token_start;
        }
        (f(self.x + self.w), bottom)
    }

    fn draw_paragraphs(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>) -> f64 {
        self.x_text = self.x;
        self.row_open = false;
        self.row_placed = false;
        self.first_row = false;
        self.starts_paragraph = false;
        self.join_reserved = false;
        self.leading_space = false;
        self.row_end_space = false;
        self.row.clear();
        self.row_bottom = self.y;
        let mut bottom = self.y;
        while self.paragraph_index < self.paragraphs.len() {
            let pi = self.paragraph_index;
            while self.line_index < self.paragraphs[pi].lines.len() {
                let lr = (pi, self.line_index);
                if !self.row_open && !self.open_row(fonts, lr) {
                    self.draw_row(fonts, page.as_deref_mut(), false);
                    return bottom.max(self.row_bottom);
                }
                if self.line_index == 0 && self.base_line.is_none_or(|b| b.0 != pi) {
                    self.base_line = Some(self.main_text(pi));
                }
                if self.tokens.is_none() {
                    if self.line_index == 0 {
                        let line = self.line(lr);
                        let y1 = f(self.y_text - fonts[line.font].get_ascent(line.font_size));
                        let (x, x_text, y_text) = (self.x, self.x_text, self.y_text);
                        let p = &mut self.paragraphs[pi];
                        p.x1 = x;
                        p.y1 = y1;
                        p.x_text = x_text;
                        p.y_text = y_text;
                    }
                    self.tokens = Some(self.tokenize(fonts, lr).into_iter().map(Rc::from).collect());
                    self.token_index = 0;
                    self.token_start = 0;
                }
                if !self.draw_tokens(fonts, page.as_deref_mut(), pi, lr) {
                    self.draw_row(fonts, page.as_deref_mut(), false);
                    return bottom.max(self.row_bottom);
                }
                let line = self.line(lr);
                let y2 = f(self.y_text + fonts[line.font].get_descent(line.font_size));
                let line_breaks = line.line_breaks;
                let x_text = self.x_text;
                let p = &mut self.paragraphs[pi];
                p.x2 = x_text;
                p.y2 = y2;
                bottom = y2;
                self.tokens = None;
                self.token_index = 0;
                self.token_start = 0;
                self.line_index += 1;
                if line_breaks > 0 && self.line_index < self.paragraphs[pi].lines.len() {
                    self.draw_row(fonts, page.as_deref_mut(), true);
                    self.x_text = self.x;
                    self.row_open = false;
                    self.space_after_row(fonts, lr);
                    if line_breaks > 1 {
                        let advance = self.line_advance(fonts, self.line(lr));
                        self.next_baseline = f(self.next_baseline + f(f((line_breaks - 1) as f64) * advance));
                    }
                }
            }
            self.draw_row(fonts, page.as_deref_mut(), true);
            self.x_text = self.x;
            self.row_open = false;
            if let Some(last) = self.paragraphs[pi].lines.last() {
                let mut descent = fonts[last.font].get_descent(last.font_size);
                // A larger text in the last row: the next paragraph under
                // its descent, the deeper
                if let Some(t) = self.taller_than_base(fonts) {
                    let tallest = self.line(t);
                    descent = descent.max(fonts[tallest.font].get_descent(tallest.font_size));
                }
                self.next_baseline = f(self.y_text + descent);
                self.starts_paragraph = true;
            }
            self.paragraph_index += 1;
            self.line_index = 0;
        }
        bottom.max(self.row_bottom)
    }

    /// openRow: a row for the text line, under the row before it, or false
    /// when it does not fit the frame
    fn open_row(&mut self, fonts: &[Font], lr: LineRef) -> bool {
        self.find_grid();
        // The first row of a paragraph, or of the frame, is placed for the
        // paragraph's main text when it is larger than the text the row
        // starts with, inline code: placed for the code, the row was lowered
        // for the text after it, by a whole line of the grid
        let mut lead = lr;
        let pi = self.paragraph_index;
        if (!self.row_placed || self.starts_paragraph)
            && pi < self.paragraphs.len()
            && !self.paragraphs[pi].lines.is_empty()
        {
            if self.lead_of != Some(pi) {
                self.lead_of = Some(pi);
                self.lead_main = self.main_text(pi);
            }
            let main = self.lead_main;
            if self.line(main).font_size > self.line(lr).font_size {
                lead = main;
            }
        }
        let line = self.line(lead);
        let font = &fonts[line.font];
        let mut baseline = f(self.y + font.get_ascent(line.font_size));
        if self.row_placed {
            baseline = self.next_baseline;
            if self.starts_paragraph {
                // The empty line, one line of the grid, then the ascent
                let grid = self.line(self.grid_line.unwrap_or(lr));
                let gap = self.line_advance(fonts, grid);
                baseline = f(baseline + f(gap + font.get_ascent(line.font_size)));
            }
        }
        baseline = self.on_grid(fonts, baseline);
        if self.h > 0.0 && self.row_placed && f(baseline + font.get_descent(line.font_size)) > f(self.y + self.h) {
            return false;
        }
        self.x_text = self.x;
        self.y_text = baseline;
        self.row_line = Some(lead);
        if self.row_placed && !self.starts_paragraph && self.spacing_line.is_some() {
            self.row_line = self.spacing_line;
        }
        self.row_open = true;
        self.first_row = !self.row_placed;
        self.row_placed = true;
        self.starts_paragraph = false;
        true
    }

    /// drawTokens: the tokens of the text line from where it stopped, in
    /// rows, each row drawn as it is full; false when a row does not fit
    fn draw_tokens(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, pi: usize, lr: LineRef) -> bool {
        if self.rises_out_of_frame(fonts, lr) {
            return false;
        }
        let m = Measure::of(self.line(lr));
        let mut buf: Vec<u32> = Vec::new();
        let mut run_length = 0.0;
        let joins_next_line = self.paragraphs[pi].joins_previous(self.line_index + 1);
        let space_moves = !joins_next_line && self.paragraphs[pi].space_moves_to_next(fonts, self.line_index);
        loop {
            let count = self.tokens.as_ref().map_or(0, |t| t.len());
            if self.token_index >= count {
                break;
            }
            if !self.row_open && !self.open_row(fonts, lr) {
                return false;
            }
            let last = self.token_index == count - 1;
            let joins_next = last && joins_next_line;
            let space_to_next = last && space_moves;
            let leading = self.leading_space && self.token_index == 0 && self.x_text > self.x;
            self.leading_space = false;
            let shared = self.tokens.as_ref().unwrap()[self.token_index].clone();
            let with_space: Vec<u32>;
            let token: &[u32] = if leading {
                let t = &shared[self.token_start..];
                let mut l = Vec::with_capacity(t.len() + 1);
                l.push(0x20);
                l.extend_from_slice(t);
                with_space = l;
                &with_space
            } else {
                &shared[self.token_start..]
            };
            // textOf: the token, and the space after it but when it joins the
            // next line or its space moves to it
            let add_text = |buf: &mut Vec<u32>| -> f64 {
                let start = buf.len();
                buf.extend_from_slice(token);
                if !(joins_next || space_to_next) {
                    buf.push(0x20);
                }
                m.width(fonts, &buf[start..])
            };
            let available = f(f(self.x + self.w) - self.x_text);
            let reserved = self.join_reserved && self.token_index == 0;
            self.join_reserved = false;
            let token_width = width_within(fonts, m, token, f(available - run_length));
            let mut joined = 0.0;
            if joins_next {
                joined = self.joined_width(fonts, pi, self.line_index, f(run_length + token_width), available);
            }
            if reserved || f(f(run_length + token_width) + joined) <= available {
                run_length = f(run_length + add_text(&mut buf));
                self.token_index += 1;
                self.token_start = 0;
                self.join_reserved = joins_next;
                self.leading_space = space_to_next;
                continue;
            }
            if joins_next && buf.is_empty() && self.x_text == self.x && f(run_length + token_width) <= available {
                run_length = f(run_length + add_text(&mut buf));
                self.token_index += 1;
                self.token_start = 0;
                continue;
            }
            let room = f(available - run_length);
            // The rest of a token broken at a soft hyphen goes on from
            // after it, not copied
            let hyphen = soft_hyphen_break_at(token, room, &|head: &[u32]| m.width(fonts, head));
            if let Some(k) = hyphen {
                buf.extend_from_slice(&token[..k]);
                buf.push(0x2d);
                self.token_start += k + 1 - usize::from(leading);
            } else if buf.is_empty() && self.x_text == self.x {
                let head = self.head_that_fits(fonts, m, token);
                if head == token.len() {
                    run_length = f(run_length + add_text(&mut buf));
                    self.token_index += 1;
                    self.token_start = 0;
                    self.leading_space = space_to_next;
                    continue;
                }
                buf.extend_from_slice(&token[..head]);
                // (A leading space is never here: it needs the row begun)
                self.token_start += head - usize::from(leading);
            }
            if leading && buf.is_empty() {
                self.row_end_space = true;
            }
            self.add_to_row(pi, lr, std::mem::take(&mut buf), false);
            self.draw_row(fonts, page.as_deref_mut(), false);
            run_length = 0.0;
            self.x_text = self.x;
            self.row_open = false;
            self.space_after_row(fonts, lr);
        }
        let width = m.width(fonts, &buf);
        self.add_to_row(pi, lr, buf, true);
        self.x_text = f(self.x_text + width);
        true
    }

    /// joinedWidth: of the first words of the text lines joined to this one,
    /// which go on its row with its last token
    fn joined_width(&self, fonts: &[Font], pi: usize, index: usize, before: f64, available: f64) -> f64 {
        let paragraph = &self.paragraphs[pi];
        let mut width = 0.0;
        let mut i = index + 1;
        while i < paragraph.lines.len() && (i == index + 1 || paragraph.joins_previous(i)) {
            let line = &paragraph.lines[i];
            let words = split_on_whitespace(&runes_of(&line.text));
            let first: &[u32] = words.first().map_or(&[], |w| w.as_slice());
            width = f(width + Measure::of(line).width(fonts, first));
            if words.len() > 1 || f(before + width) > available {
                break;
            }
            i += 1;
        }
        width
    }

    /// headThatFits: the length of the start of the token, whole
    /// characters, that fits the width of the frame, one character at least
    fn head_that_fits(&self, fonts: &[Font], m: Measure, token: &[u32]) -> usize {
        let mut end = next_character_break_in(token, 0);
        let mut run = m.run(fonts, &token[..end]);
        while end < token.len() {
            let next = next_character_break_in(token, end);
            let grown = m.join(fonts, run, &token[end..next]);
            if m.width_of(fonts, grown, &token[..next]) > self.w {
                break;
            }
            end = next;
            run = grown;
        }
        end
    }

    /// risesOutOfFrame: the text line, larger than the row's, would lower
    /// the row past the bottom of the frame
    fn rises_out_of_frame(&self, fonts: &[Font], lr: LineRef) -> bool {
        let Some(row_lr) = self.row_line else {
            return false;
        };
        let line = self.line(lr);
        let row_line = self.line(row_lr);
        if self.h <= 0.0 || self.first_row || !self.row_open || line.font_size <= row_line.font_size {
            return false;
        }
        let font = &fonts[line.font];
        let rise = f(font.get_ascent(line.font_size) - fonts[row_line.font].get_ascent(row_line.font_size));
        f(self.on_grid(fonts, f(self.y_text + rise)) + font.get_descent(line.font_size)) > f(self.y + self.h)
    }

    fn add_to_row(&mut self, pi: usize, lr: LineRef, text: Vec<u32>, ends_text_line: bool) {
        let p = &self.paragraphs[pi];
        let first = self.row.is_empty() && self.line_index == 0 && self.x_text == p.x_text && self.y_text == p.y_text;
        self.row.push(RowPart {
            line: lr,
            text,
            x: self.x_text,
            paragraph: pi,
            starts_paragraph: first,
            ends_text_line,
        });
    }

    /// drawRow: the parts of the row, aligned as its paragraph says, a
    /// justified row's words spread to the width but for the last row
    fn draw_row(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, last_row_of_paragraph: bool) {
        self.join_reserved = false;
        self.leading_space = false;
        let end_space = self.row_end_space;
        self.row_end_space = false;
        if self.row.is_empty() {
            return;
        }
        self.lower_row(fonts);
        self.row_tallest = None;
        for part in &self.row {
            if !part.text.is_empty()
                && self.row_tallest.is_none_or(|t| {
                    self.line_advance(fonts, self.line(part.line)) > self.line_advance(fonts, self.line(t))
                })
            {
                self.row_tallest = Some(part.line);
            }
        }
        for part in &self.row {
            if !part.text.is_empty() {
                let line = self.line(part.line);
                self.row_bottom = self.row_bottom.max(f(self.y_text + fonts[line.font].get_descent(line.font_size)));
            }
        }
        let paragraph = &self.paragraphs[self.row[0].paragraph];
        let alignment = if paragraph.explicit_alignment { paragraph.alignment } else { ParagraphAlignment::Left };
        let last = self.row.last().unwrap();
        let trimmed = last.text.len() - last.text.iter().rev().take_while(|&&c| c == 0x20).count();
        let row_width = f(f(last.x + Measure::of(self.line(last.line)).width(fonts, &last.text[..trimmed])) - self.x);
        if alignment == ParagraphAlignment::Justify && !last_row_of_paragraph {
            self.draw_justified_row(fonts, page, end_space);
        } else {
            let mut shift = 0.0;
            if alignment == ParagraphAlignment::Right {
                shift = f(self.w - row_width);
            } else if alignment == ParagraphAlignment::Center {
                shift = f(f(self.w - row_width) / 2.0);
            }
            if shift < 0.0 {
                shift = 0.0;
            }
            let last_with_text = self.last_with_text();
            let row = std::mem::take(&mut self.row);
            for (i, part) in row.iter().enumerate() {
                let ends_with_space = part.text.last() == Some(&0x20);
                let source = self.line(part.line);
                let m = Measure::of(source);
                let mut line;
                let spaced;
                let runes: &[u32] = if end_space && Some(i) == last_with_text && !ends_with_space {
                    spaced = with_space(&part.text);
                    line = source.copy_with_text(&str_of(&spaced));
                    line.is_last_token = true;
                    &spaced
                } else {
                    line = source.copy_with_text(&str_of(&part.text));
                    if last_row_of_paragraph && Some(i) == last_with_text && ends_with_space {
                        line.is_last_token = true;
                    }
                    &part.text
                };
                line.set_location(f(part.x + shift), self.y_text);
                let restore =
                    self.begin_paragraph_element(page.as_deref_mut(), part.paragraph, f(part.x + shift), self.y_text);
                self.tell(page.is_some(), &line, Some(part.line));
                if let Some(p) = page.as_deref_mut() {
                    line.draw_runes(p, runes);
                }
                restore_parents(page.as_deref_mut(), restore);
                if part.starts_paragraph {
                    let p = &mut self.paragraphs[part.paragraph];
                    p.x_text = f(p.x_text + shift);
                }
                if part.ends_text_line {
                    let x2 = f(f(part.x + m.width(fonts, &part.text)) + shift);
                    self.paragraphs[part.paragraph].x2 = x2;
                }
            }
        }
        self.row.clear();
    }

    /// spaceAfterRow: the next row a line's advance under this one, of the
    /// row's tallest text; when that is larger than the paragraph's main
    /// text, only the part of its advance under the baseline, and then the
    /// main text's ascent: a large word makes its own row taller, not the
    /// rows after it
    fn space_after_row(&mut self, fonts: &[Font], lr: LineRef) {
        if let Some(t) = self.taller_than_base(fonts) {
            let base = self.base_line.unwrap();
            let tallest = self.line(t);
            let b = self.line(base);
            // Never less than the main text's own: a word a little taller
            // in a font of less descent does not bring the next row closer
            let below = f(self.line_advance(fonts, tallest) - fonts[tallest.font].get_ascent(tallest.font_size))
                .max(f(self.line_advance(fonts, b) - fonts[b.font].get_ascent(b.font_size)));
            self.next_baseline = f(self.y_text + f(below + fonts[b.font].get_ascent(b.font_size)));
            self.spacing_line = Some(base);
            return;
        }
        let tallest = self.row_tallest.unwrap_or(lr);
        self.next_baseline = f(self.y_text + self.line_advance(fonts, self.line(tallest)));
        self.spacing_line = Some(tallest);
    }

    /// The row's tallest text line when its ascent is above the paragraph's
    /// main text's
    fn taller_than_base(&self, fonts: &[Font]) -> Option<LineRef> {
        let (t, b) = (self.row_tallest?, self.base_line?);
        let (tl, bl) = (self.line(t), self.line(b));
        (t.0 == b.0 && fonts[tl.font].get_ascent(tl.font_size) > fonts[bl.font].get_ascent(bl.font_size)).then_some(t)
    }

    /// mainText: the paragraph's text line of the most characters, the
    /// first of them
    fn main_text(&self, pi: usize) -> LineRef {
        let mut best = (pi, 0);
        let mut most = 0;
        for (i, line) in self.paragraphs[pi].lines.iter().enumerate() {
            let n = line.text.chars().count();
            if n > most {
                most = n;
                best = (pi, i);
            }
        }
        best
    }

    fn line_advance(&self, fonts: &[Font], line: &TextLine) -> f64 {
        let font = &fonts[line.font];
        f(f(font.get_body_height(line.font_size) + font.get_line_gap(line.font_size)) * self.line_spacing)
    }

    /// lowerRow: the row lowered by as much as its larger text rises above
    /// the ascent of the text line it was opened for
    fn lower_row(&mut self, fonts: &[Font]) {
        let Some(row_lr) = self.row_line else {
            return;
        };
        let row_line = self.line(row_lr);
        let row_size = row_line.font_size;
        let ascent = fonts[row_line.font].get_ascent(row_size);
        let mut rise: f64 = 0.0;
        for part in &self.row {
            let line = self.line(part.line);
            if !part.text.is_empty() && line.font_size > row_size {
                rise = rise.max(f(fonts[line.font].get_ascent(line.font_size) - ascent));
            }
        }
        if rise == 0.0 {
            return;
        }
        // Lowered to the next line of the grid that leaves it room
        rise = f(self.on_grid(fonts, f(self.y_text + rise)) - self.y_text);
        self.y_text = f(self.y_text + rise);
        let y_text = self.y_text;
        for k in 0..self.row.len() {
            let (pi, lr, starts, ends) = {
                let part = &self.row[k];
                (part.paragraph, part.line, part.starts_paragraph, part.ends_text_line)
            };
            if starts {
                let p = &mut self.paragraphs[pi];
                p.y_text = f(p.y_text + rise);
            }
            if ends {
                let line = self.line(lr);
                let y2 = f(y_text + fonts[line.font].get_descent(line.font_size));
                self.paragraphs[pi].y2 = y2;
            }
        }
    }

    /// beginParagraphElement: the element of the paragraph's structure, in
    /// the list and its item when it has a label, which its text lines are
    /// marked content of; returns the parents to put back
    fn begin_paragraph_element(
        &mut self,
        page: Option<&mut PageRef>,
        pi: usize,
        x: f64,
        y: f64,
    ) -> Option<(Option<ElemId>, Option<ElemId>)> {
        let page = page?;
        if self.element_paragraph != Some(pi) {
            self.element_paragraph = Some(pi);
            self.close_item(page);
            let continued = self.continued_paragraph == Some(pi);
            if self.paragraphs[pi].list_label.is_some() {
                if !self.in_list {
                    page.begin_struct_element("L");
                    self.in_list = true;
                }
                page.begin_struct_element("LI");
                if !continued {
                    let paragraph = &self.paragraphs[pi];
                    let mut label = paragraph.list_label.clone().unwrap();
                    label.structure_type = "Lbl".into();
                    label.set_location(f(x - paragraph.list_label_indent), y);
                    self.tell(true, &label, None);
                    label.draw_on(page);
                    self.paragraphs[pi].list_label = Some(label);
                }
                page.begin_struct_element("LBody");
                self.in_item = true;
            } else {
                self.close_list(Some(page));
            }
            let parent = page.page.struct_parent;
            let structure = self.paragraphs[pi].structure_type.clone();
            self.element = page.add_struct_element(parent, &structure, "", false);
            let paragraph = &self.paragraphs[pi];
            if self.element.is_some() && !paragraph.lines.is_empty() && !continued {
                let text = paragraph.text();
                let top = f(y - paragraph.lines[0].font_size);
                page.note_heading(&structure, &text, top);
            }
        }
        let element = self.element?;
        let parent = page.page.struct_parent;
        let mcid_parent = page.page.mcid_parent;
        page.page.struct_parent = Some(element);
        page.page.mcid_parent = Some(element);
        Some((parent, mcid_parent))
    }

    fn close_item(&mut self, page: &mut PageRef) {
        if self.in_item {
            page.end_struct_element(); // The LBody
            page.end_struct_element(); // The LI
            self.in_item = false;
        }
    }

    fn close_list(&mut self, page: Option<&mut PageRef>) {
        let Some(page) = page else {
            return;
        };
        self.close_item(page);
        if self.in_list {
            page.end_struct_element(); // The L
            self.in_list = false;
        }
    }

    /// drawJustifiedRow: the words of the row, the room left spread between them
    fn draw_justified_row(&mut self, fonts: &[Font], page: Option<&mut PageRef>, end_space: bool) {
        let mut spaces = 0;
        for (i, part) in self.row.iter().enumerate() {
            for (j, &c) in part.text.iter().enumerate() {
                if c == 0x20 && self.has_word_after(i, j + 1) {
                    spaces += 1;
                }
            }
        }
        let mut dx = 0.0;
        if spaces > 0 {
            let width = self.place_words(fonts, None, 0.0, end_space, false);
            dx = f(f(f(self.x + self.w) - width) / spaces as f64);
        }
        self.place_words(fonts, page, dx, end_space, true);
    }

    fn place_words(
        &mut self,
        fonts: &[Font],
        mut page: Option<&mut PageRef>,
        dx: f64,
        end_space: bool,
        draw: bool,
    ) -> f64 {
        let mut x_word = self.x;
        let mut word_end = self.x;
        for i in 0..self.row.len() {
            let text = std::mem::take(&mut self.row[i].text);
            let lr = self.row[i].line;
            let pi = self.row[i].paragraph;
            let m = Measure::of(self.line(lr));
            let mut start = 0;
            while start < text.len() {
                let end = text[start..].iter().position(|&c| c == 0x20).map_or(text.len(), |k| start + k);
                if end > start && !draw {
                    x_word = f(x_word + m.width(fonts, &text[start..end]));
                    word_end = x_word;
                } else if end > start {
                    let word = &text[start..end];
                    let mut space_after = end < text.len();
                    if !space_after {
                        space_after = match self.text_after(i) {
                            Some(next) => next.first() == Some(&0x20),
                            None => end_space,
                        };
                    }
                    let mut line = if space_after {
                        let mut l = self.line(lr).copy_with_text(&str_of(&with_space(word)));
                        l.is_last_token = true;
                        l
                    } else {
                        self.line(lr).copy_with_text(&str_of(word))
                    };
                    line.set_location(x_word, self.y_text);
                    let restore = self.begin_paragraph_element(page.as_deref_mut(), pi, x_word, self.y_text);
                    self.tell(page.is_some(), &line, Some(lr));
                    if let Some(p) = page.as_deref_mut() {
                        line.draw_on(p);
                    }
                    restore_parents(page.as_deref_mut(), restore);
                    x_word = f(x_word + m.width(fonts, word));
                    word_end = x_word;
                }
                if end < text.len() {
                    x_word = f(x_word + m.width(fonts, &[0x20]));
                    if self.has_word_after_in(&text, i, end + 1) {
                        x_word = f(x_word + dx);
                    }
                }
                start = end + 1;
            }
            self.row[i].text = text;
            if draw && self.row[i].ends_text_line {
                self.paragraphs[pi].x2 = x_word;
            }
        }
        word_end
    }

    fn last_with_text(&self) -> Option<usize> {
        self.row.iter().rposition(|p| !p.text.is_empty())
    }

    fn text_after(&self, part_index: usize) -> Option<&[u32]> {
        self.row[part_index + 1..].iter().find(|p| !p.text.is_empty()).map(|p| p.text.as_slice())
    }

    fn has_word_after(&self, part_index: usize, index: usize) -> bool {
        self.has_word_after_in(&self.row[part_index].text, part_index, index)
    }

    /// hasWordAfter, the text of the part given, as place_words holds it
    fn has_word_after_in(&self, text: &[u32], part_index: usize, index: usize) -> bool {
        if text.iter().skip(index).any(|&c| c != 0x20) {
            return true;
        }
        self.row[part_index + 1..].iter().any(|p| p.text.iter().any(|&c| c != 0x20))
    }

    /// tokenize: the words of the text line, at its white space, or at its
    /// runs of spaces kept, for code; CJK text in pieces each as wide as
    /// the frame, ended where a line may end
    fn tokenize(&self, fonts: &[Font], lr: LineRef) -> Vec<Vec<u32>> {
        let line = self.line(lr);
        let text = runes_of(&line.text);
        if !is_cjk(&text) {
            if line.keep_spaces && line.text.contains("  ") {
                return split_keeping_spaces(&text);
            }
            return split_on_whitespace(&text);
        }
        let m = Measure::of(line);
        let mut list = Vec::new();
        let mut buf: Vec<u32> = Vec::new();
        let mut run = m.run(fonts, &[]);
        for &ch in &text {
            buf.push(ch);
            let grown = m.join(fonts, run, &[ch]);
            if m.width_of(fonts, grown, &buf) <= self.w {
                run = grown;
                continue;
            }
            buf.pop();
            let full = std::mem::take(&mut buf);
            let end = cjk_line_end(&full, ch);
            if end > 0 {
                list.push(full[..end].to_vec());
            }
            buf = full[end..].to_vec();
            buf.push(ch);
            run = m.run(fonts, &buf);
        }
        if !buf.is_empty() {
            list.push(buf);
        }
        list
    }
}

fn restore_parents(page: Option<&mut PageRef>, saved: Option<(Option<ElemId>, Option<ElemId>)>) {
    if let (Some(page), Some((parent, mcid_parent))) = (page, saved) {
        page.page.struct_parent = parent;
        page.page.mcid_parent = mcid_parent;
    }
}

/// widthWithin: the width of the text, measured no further than the first
/// of its starts, of 64, 128, 256... characters, wider than the limit
fn width_within(fonts: &[Font], m: Measure, text: &[u32], limit: f64) -> f64 {
    let mut count = 64;
    loop {
        let end = count.min(text.len());
        let width = m.width(fonts, &text[..end]);
        if end == text.len() || width > limit {
            return width;
        }
        count *= 2;
    }
}

/// nextCharacterBreakIn: where the character at i ends, with its leading
/// vowels before it and the marks that stay with it after it
fn next_character_break_in(text: &[u32], from: usize) -> usize {
    let mut i = from;
    let mut ch = text[i];
    i += 1;
    while is_leading_vowel(ch) && i < text.len() {
        ch = text[i];
        i += 1;
    }
    while i < text.len() {
        ch = text[i];
        if !stays_with_previous(ch) {
            break;
        }
        i += 1;
    }
    i
}

/// splitKeepingSpaces: the tokens of code, each run of spaces but its last
/// kept with the token before it
fn split_keeping_spaces(text: &[u32]) -> Vec<Vec<u32>> {
    let mut list = Vec::new();
    let mut start = 0;
    for i in 0..text.len() {
        if text[i] == 0x20 && i > start && (i + 1 == text.len() || text[i + 1] != 0x20) {
            list.push(text[start..i].to_vec());
            start = i + 1;
        }
    }
    if start < text.len() {
        list.push(text[start..].to_vec());
    }
    list
}
