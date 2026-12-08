//! The path data of SVG, its commands made the moves, lines and cubic
//! curves of PDF, computed in float32 where it matters, so the same path
//! always gives the same bytes.

use crate::font::f;
use crate::trig;
use std::f64::consts::PI;

fn two_thirds() -> f64 {
    f(2.0 / 3.0)
}

/// An operation of PDF, M, L, C or Z, and whether it is inside a curve an
/// arc was made of
#[derive(Clone, Copy, Debug)]
pub struct PathOp {
    pub cmd: char,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub x: f64,
    pub y: f64,
    pub inner: bool,
}

pub fn new_path_op(cmd: char, x: f64, y: f64) -> PathOp {
    PathOp { cmd, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, x, y, inner: false }
}

/// A command of the path data and its arguments, each where it is in the
/// text
pub struct Command<'a> {
    pub cmd: char,
    pub args: Vec<&'a str>,
}

fn set_cubic(op: &mut PathOp, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
    op.x1 = x1;
    op.y1 = y1;
    op.x2 = x2;
    op.y2 = y2;
    op.x = x;
    op.y = y;
}

const COMMANDS: &str = "MmLlHhVvQqTtCcSsAaZz";

pub fn is_svg_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r')
}

pub fn after_exponent(n: &str) -> bool {
    n.ends_with('e') || n.ends_with('E')
}

fn is_arc_flag(op: &Command) -> bool {
    if op.cmd != 'A' && op.cmd != 'a' {
        return false;
    }
    let a = op.args.len() % 7;
    a == 3 || a == 4
}

/// A number of SVG: [+-]? (digits [. digits?] | . digits) ([eE] [+-]? digits)?
pub fn is_svg_number(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut frac_digits = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let s = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - s;
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let s = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == s {
            return false;
        }
    }
    i == b.len()
}

/// A number of SVG, or inf, infinity or nan, parsed as the Go standard
/// library's strconv.ParseFloat parses it;
/// None for text that is neither, or a finite number out of range
pub fn parse_go_float(text: &str, bits32: bool) -> Option<f64> {
    // inf, infinity and nan in any case, not a lowercase copy of each number
    let body = text.trim_start_matches(['+', '-']);
    let named = |name: &str| body.eq_ignore_ascii_case(name);
    if (text.len() - body.len()) <= 1 && (named("inf") || named("infinity") || named("nan")) {
        return Some(if named("nan") {
            f64::NAN
        } else if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if !is_svg_number(text) {
        return None;
    }
    let n = if bits32 { text.parse::<f32>().ok()? as f64 } else { text.parse::<f64>().ok()? };
    n.is_finite().then_some(n)
}

fn float(text: &str) -> Result<f64, String> {
    if !is_svg_number(text) {
        return Err(format!("the number {text} is not a number of SVG"));
    }
    let n = text.parse::<f32>().map_err(|e| e.to_string())? as f64;
    if !n.is_finite() {
        return Err(format!("strconv.ParseFloat: parsing \"{text}\": value out of range"));
    }
    Ok(n)
}

/// The commands of the path data, each with its arguments. An argument is
/// the characters of the text from where it starts to where it ends, none
/// left out between: a slice of the text, not a String of its own.
pub fn get_operations(path: &str) -> Vec<Command<'_>> {
    let mut ops = Vec::new();
    let mut op = Command { cmd: ' ', args: Vec::new() };
    // The token, path[start..end], and whether it has a point
    let (mut start, mut end, mut dot) = (0, 0, false);
    let (mut token, mut started) = (false, false);
    for (i, ch) in path.char_indices() {
        let next = i + ch.len_utf8();
        if COMMANDS.contains(ch) {
            if token {
                op.args.push(&path[start..end]);
            }
            token = false;
            if started {
                ops.push(op);
            }
            op = Command { cmd: ch, args: Vec::new() };
            started = true;
        } else if is_svg_space(ch) || ch == ',' {
            if token {
                op.args.push(&path[start..end]);
            }
            token = false;
        } else if ch == '-' || ch == '+' {
            if token && !after_exponent(&path[start..end]) {
                op.args.push(&path[start..end]);
                token = false;
            }
            if !token {
                (start, dot) = (i, false);
            }
            token = true;
            end = next;
        } else if ch == '.' {
            if token && dot {
                op.args.push(&path[start..end]);
                token = false;
            }
            if !token {
                start = i;
            }
            token = true;
            dot = true;
            end = next;
        } else if !token && is_arc_flag(&op) && (ch == '0' || ch == '1') {
            op.args.push(&path[i..next]);
        } else {
            if !token {
                (start, dot) = (i, false);
            }
            token = true;
            end = next;
        }
    }
    if token {
        op.args.push(&path[start..end]);
    }
    if started {
        ops.push(op);
    }
    ops
}

/// The operations made those of PDF: M, L, C and Z, absolute. Of the last
/// operation, what a T or an S after it reflects: the command it was made
/// of, and the control point of a quadratic curve
pub fn to_pdf(list: &[Command]) -> Result<Vec<PathOp>, String> {
    let mut ops: Vec<PathOp> = Vec::new();
    let mut last = new_path_op(' ', 0.0, 0.0);
    let (mut from, mut q) = ('\0', (0.0, 0.0));
    let (mut x0, mut y0) = (0.0, 0.0);
    for op in list {
        if last.cmd == 'Z' && !matches!(op.cmd, 'M' | 'm' | 'Z' | 'z') {
            let mut p = new_path_op('M', x0, y0);
            p.inner = true;
            ops.push(p);
            (last, from, q) = (p, '\0', (0.0, 0.0));
        }
        let first = ops.len();
        let a = &op.args;
        let relative = op.cmd.is_ascii_lowercase();
        match op.cmd {
            'M' | 'm' => {
                let mut i = 0;
                while i + 2 <= a.len() {
                    let (mut x, mut y) = (float(a[i])?, float(a[i + 1])?);
                    if relative {
                        x += last.x;
                        y += last.y;
                    }
                    let p = if i == 0 {
                        x0 = f(x);
                        y0 = f(y);
                        new_path_op('M', f(x), f(y))
                    } else {
                        new_path_op('L', f(x), f(y))
                    };
                    ops.push(p);
                    (last, from, q) = (p, '\0', (0.0, 0.0));
                    i += 2;
                }
            }
            'L' | 'l' => {
                let mut i = 0;
                while i + 2 <= a.len() {
                    let (mut x, mut y) = (float(a[i])?, float(a[i + 1])?);
                    if relative {
                        x += last.x;
                        y += last.y;
                    }
                    let p = new_path_op('L', f(x), f(y));
                    ops.push(p);
                    (last, from, q) = (p, '\0', (0.0, 0.0));
                    i += 2;
                }
            }
            'H' | 'h' => {
                for s in a {
                    let mut x = float(s)?;
                    if relative {
                        x += last.x;
                    }
                    let p = new_path_op('L', f(x), last.y);
                    ops.push(p);
                    (last, from, q) = (p, '\0', (0.0, 0.0));
                }
            }
            'V' | 'v' => {
                for s in a {
                    let mut y = float(s)?;
                    if relative {
                        y += last.y;
                    }
                    let p = new_path_op('L', last.x, f(y));
                    ops.push(p);
                    (last, from, q) = (p, '\0', (0.0, 0.0));
                }
            }
            'Q' | 'q' => {
                let mut i = 0;
                while i + 4 <= a.len() {
                    let mut p = new_path_op('C', 0.0, 0.0);
                    let (mut x1, mut y1, mut x, mut y) =
                        (float(a[i])?, float(a[i + 1])?, float(a[i + 2])?, float(a[i + 3])?);
                    if relative {
                        x1 += last.x;
                        y1 += last.y;
                        x += last.x;
                        y += last.y;
                    }
                    let tt = two_thirds();
                    let x1c = f(last.x + f(tt * f(f(x1) - last.x)));
                    let y1c = f(last.y + f(tt * f(f(y1) - last.y)));
                    let x2c = f(f(x) + f(tt * f(f(x1) - f(x))));
                    let y2c = f(f(y) + f(tt * f(f(y1) - f(y))));
                    set_cubic(&mut p, x1c, y1c, x2c, y2c, f(x), f(y));
                    ops.push(p);
                    (last, from, q) = (p, '\0', (f(x1), f(y1)));
                    i += 4;
                }
            }
            'T' | 't' => {
                let mut i = 0;
                while i + 2 <= a.len() {
                    let mut p = new_path_op('C', 0.0, 0.0);
                    let (mut x1, mut y1) = (last.x, last.y);
                    if from == 'Q' || from == 'T' {
                        x1 = f(f(2.0 * last.x) - q.0);
                        y1 = f(f(2.0 * last.y) - q.1);
                    }
                    let (mut x, mut y) = (float(a[i])?, float(a[i + 1])?);
                    if relative {
                        x += last.x;
                        y += last.y;
                    }
                    let tt = two_thirds();
                    let x1c = f(last.x + f(tt * f(x1 - last.x)));
                    let y1c = f(last.y + f(tt * f(y1 - last.y)));
                    let x2c = f(f(x) + f(tt * f(x1 - f(x))));
                    let y2c = f(f(y) + f(tt * f(y1 - f(y))));
                    set_cubic(&mut p, x1c, y1c, x2c, y2c, f(x), f(y));
                    ops.push(p);
                    (last, from, q) = (p, 'T', (x1, y1));
                    i += 2;
                }
            }
            'C' | 'c' => {
                let mut i = 0;
                while i + 6 <= a.len() {
                    let mut p = new_path_op('C', 0.0, 0.0);
                    let mut v = [0.0; 6];
                    for j in 0..6 {
                        v[j] = float(a[i + j])?;
                    }
                    if relative {
                        for j in (0..6).step_by(2) {
                            v[j] += last.x;
                            v[j + 1] += last.y;
                        }
                    }
                    set_cubic(&mut p, f(v[0]), f(v[1]), f(v[2]), f(v[3]), f(v[4]), f(v[5]));
                    ops.push(p);
                    (last, from, q) = (p, '\0', (0.0, 0.0));
                    i += 6;
                }
            }
            'S' | 's' => {
                let mut i = 0;
                while i + 4 <= a.len() {
                    let mut p = new_path_op('C', 0.0, 0.0);
                    let (mut x1, mut y1) = (last.x, last.y);
                    if from == 'C' || from == 'S' {
                        x1 = f(f(2.0 * last.x) - last.x2);
                        y1 = f(f(2.0 * last.y) - last.y2);
                    }
                    let (mut x2, mut y2, mut x, mut y) =
                        (float(a[i])?, float(a[i + 1])?, float(a[i + 2])?, float(a[i + 3])?);
                    if relative {
                        x2 += last.x;
                        y2 += last.y;
                        x += last.x;
                        y += last.y;
                    }
                    set_cubic(&mut p, x1, y1, f(x2), f(y2), f(x), f(y));
                    ops.push(p);
                    (last, from, q) = (p, 'S', (0.0, 0.0));
                    i += 4;
                }
            }
            'A' | 'a' => {
                let mut i = 0;
                while i + 7 <= a.len() {
                    let rx = float(a[i])?;
                    let ry = float(a[i + 1])?;
                    let rotation = float(a[i + 2])?;
                    let large_arc = a[i + 3] != "0";
                    let sweep = a[i + 4] != "0";
                    let (mut x, mut y) = (float(a[i + 5])?, float(a[i + 6])?);
                    if relative {
                        x = f(x + last.x);
                        y = f(y + last.y);
                    }
                    // An arc that draws nothing leaves the last as it is
                    if let Some(p) = add_arc(&mut ops, &last, rx, ry, rotation, large_arc, sweep, x, y) {
                        (last, from, q) = (p, '\0', (0.0, 0.0));
                    }
                    i += 7;
                }
            }
            'Z' | 'z' => {
                let p = new_path_op('Z', x0, y0);
                ops.push(p);
                (last, from, q) = (p, '\0', (0.0, 0.0));
            }
            _ => {}
        }
        // The command each operation of it was made of
        if ops.len() > first {
            from = op.cmd.to_ascii_uppercase();
        }
    }
    Ok(ops)
}

#[allow(clippy::too_many_arguments)]
fn add_arc(
    ops: &mut Vec<PathOp>,
    last: &PathOp,
    rx: f64,
    ry: f64,
    rotation: f64,
    large_arc: bool,
    sweep: bool,
    x: f64,
    y: f64,
) -> Option<PathOp> {
    let (x1, y1) = (last.x, last.y);
    if x1 == x && y1 == y {
        return None;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        let line = new_path_op('L', x, y);
        ops.push(line);
        return Some(line);
    }
    let phi = (rotation * PI) / 180.0;
    let cos_phi = trig::cos(phi);
    let sin_phi = trig::sin(phi);
    let dx = f(x1 - x) / 2.0;
    let dy = f(y1 - y) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        rx = f(rx * f(lambda.sqrt()));
        ry = f(ry * f(lambda.sqrt()));
    }
    let mut coef = 0.0;
    if lambda <= 1.0 {
        let rx2 = rx * rx;
        let ry2 = ry * ry;
        let num = rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p;
        let den = rx2 * y1p * y1p + ry2 * x1p * x1p;
        coef = (0.0f64).max(num / den).sqrt();
        if large_arc == sweep {
            coef = -coef;
        }
    }
    let cxp = (coef * rx * y1p) / ry;
    let cyp = (-coef * ry * x1p) / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + f(x1 + x) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + f(y1 + y) / 2.0;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta = trig::atan2(uy, ux);
    let mut delta = trig::atan2(ux * vy - uy * vx, ux * vx + uy * vy);
    if !sweep && delta > 0.0 {
        delta -= 2.0 * PI;
    } else if sweep && delta < 0.0 {
        delta += 2.0 * PI;
    }
    let quarters = delta.abs() / (PI / 2.0);
    let mut segments = (quarters - 1e-9).ceil() as i64;
    if segments < 1 && quarters > 0.0 {
        segments = 1;
    }
    if segments == 0 {
        return None;
    }
    let step = delta / segments as f64;
    let t = (4.0 / 3.0) * trig::tan(step / 4.0);
    let on =
        |u: f64, v: f64| (f(cx + rx * u * cos_phi - ry * v * sin_phi), f(cy + rx * u * sin_phi + ry * v * cos_phi));
    let mut p = *last;
    for i in 0..segments {
        let a1 = theta + i as f64 * step;
        let a2 = a1 + step;
        let (p1x, p1y) = (trig::cos(a1), trig::sin(a1));
        let (p2x, p2y) = (trig::cos(a2), trig::sin(a2));
        let c1 = on(p1x - t * p1y, p1y + t * p1x);
        let c2 = on(p2x + t * p2y, p2y - t * p2x);
        let p2 = if i < segments - 1 { on(p2x, p2y) } else { (x, y) };
        p = new_path_op('C', 0.0, 0.0);
        set_cubic(&mut p, c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
        p.inner = i < segments - 1;
        ops.push(p);
    }
    Some(p)
}
