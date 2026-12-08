//! What an SVG costs to draw, as the limits count it: 20 an element, and a number of a path or its points, an
//! element a <use> names counted again, a marker again for each vertex it is
//! drawn at, and a clip path's elements and numbers again for each element
//! it clips; an SVG that cannot be read costs nothing here, and is refused
//! where it is drawn.

use crate::strings::{fields, trim_space};
use crate::svg_image::{attribute, parse_svg_declarations, parse_svg_style_sheet, svg_url_id};
use crate::xml_parser::{NodeId, XmlDoc, decode_xml, parse_xml_skipping_doctype};
use std::collections::{HashMap, HashSet};

/// How deep, in elements, use elements and markers, the counting goes, as
/// svgCostDepth; an SVG deeper is over the limit. The engine refuses one that
/// nests more than 48 deep where it draws (9,000 use elements, each of the
/// next, took the counting as deep, past the end of its stack)
const SVG_COST_DEPTH: usize = 100;
/// The elements of path operations, which the clip paths of what they are in
/// are written again for, and those markers are drawn on, at each vertex
const SHAPES: [&str; 7] = ["path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];
const MARKED: [&str; 4] = ["path", "line", "polyline", "polygon"];
const TEMPLATES: [&str; 8] =
    ["defs", "clipPath", "mask", "pattern", "symbol", "marker", "linearGradient", "radialGradient"];
const PROPERTIES: [&str; 5] = ["marker", "marker-start", "marker-mid", "marker-end", "clip-path"];

/// The cost of the SVG, past the room room + 1
pub fn svg_cost(bytes: &[u8], room: i64) -> i64 {
    let Ok(text) = decode_xml(bytes) else { return 0 };
    let Ok(doc) = parse_xml_skipping_doctype(&text) else { return 0 };
    let n = doc.nodes.len();
    let mut c = Cost {
        doc: &doc,
        room,
        ids: HashMap::new(),
        rules: HashMap::new(),
        decls: vec![None; n],
        own: vec![None; n],
        clips: vec![None; n],
        drawing: HashSet::new(),
        reusing: HashSet::new(),
    };
    c.collect(doc.root);
    c.of(doc.root, false, 0, &Default::default(), false, 1)
}

/// What an element gives a property, its marker-start, marker-mid,
/// marker-end or clip-path: whether it sets it, and the elements it may
/// name, those of a style sheet's rules as well, whichever applies
#[derive(Clone, Default)]
struct Slot {
    set: bool,
    nodes: Vec<NodeId>,
}

type Markers = [Vec<NodeId>; 3];

/// The elements by their ids, the declarations of markers and clip paths of
/// the style sheets by class, what each element declares and its own cost,
/// each clip path's, the elements being drawn and those drawn again, as the
/// engine's reader keeps them, and what is left of the limit
struct Cost<'a> {
    doc: &'a XmlDoc,
    room: i64,
    ids: HashMap<&'a str, NodeId>,
    rules: HashMap<String, Vec<(String, String)>>,
    decls: Vec<Option<std::rc::Rc<[Slot; 4]>>>,
    own: Vec<Option<(i64, i64)>>,
    clips: Vec<Option<i64>>,
    drawing: HashSet<NodeId>,
    reusing: HashSet<NodeId>,
}

fn with(nodes: &mut Vec<NodeId>, node: NodeId) {
    if !nodes.contains(&node) {
        nodes.push(node);
    }
}

impl<'a> Cost<'a> {
    /// Each id its first element, in the order of the document, as the
    /// engine reads it: an id of a prefix too, and no empty one; and the
    /// declarations of markers and clip paths of each rule of the style
    /// sheets
    fn collect(&mut self, root: NodeId) {
        let mut elements = vec![root];
        while let Some(node) = elements.pop() {
            let n = &self.doc.nodes[node];
            if let Some(id) = attribute(&n.attributes, "id")
                && !id.is_empty()
                && !self.ids.contains_key(id)
            {
                self.ids.insert(id, node);
            }
            if n.local_name() == "style" {
                for rule in parse_svg_style_sheet(&n.text) {
                    let declarations: Vec<(String, String)> = rule
                        .declarations
                        .iter()
                        .filter(|(name, _)| PROPERTIES.contains(&name.as_str()))
                        .cloned()
                        .collect();
                    if !declarations.is_empty() {
                        self.rules.entry(rule.class_name).or_default().extend(declarations);
                    }
                }
            }
            elements.extend(n.children.iter().rev());
        }
    }

    /// How many numbers the d and the points of the element have, and how
    /// many closings its d
    fn own_cost(&mut self, node: NodeId) -> (i64, i64) {
        if let Some(own) = self.own[node] {
            return own;
        }
        let mut own = (0, 0);
        for (name, value) in &self.doc.nodes[node].attributes {
            if name == "d" || name == "points" {
                own.0 += svg_numbers(value);
            }
            if name == "d" {
                own.1 += value.bytes().filter(|&b| b == b'z' || b == b'Z').count() as i64;
            }
        }
        self.own[node] = Some(own);
        own
    }

    /// What the element gives its markers and its clip path, as
    /// elementState sets them: its attributes, the rules for its classes,
    /// and its style attribute
    fn decls_of(&mut self, node: NodeId) -> std::rc::Rc<[Slot; 4]> {
        if let Some(d) = &self.decls[node] {
            return d.clone();
        }
        let mut d: [Slot; 4] = Default::default();
        let n = &self.doc.nodes[node];
        let (mut class, mut style) = (None, None);
        for (name, value) in &n.attributes {
            if name.contains(':') {
                continue;
            }
            self.declare(&mut d, name, value, false);
            if name == "class" && class.is_none() {
                class = Some(value.as_str());
            }
            if name == "style" && style.is_none() {
                style = Some(value.as_str());
            }
        }
        let mut seen = HashSet::new();
        for name in fields(class.unwrap_or("")) {
            if !seen.insert(name) {
                continue;
            }
            if let Some(declarations) = self.rules.get(name) {
                for (property, value) in declarations {
                    self.declare(&mut d, property, value, true);
                }
            }
        }
        for (property, value) in parse_svg_declarations(style.unwrap_or("")) {
            self.declare(&mut d, &property, &value, false);
        }
        let d = std::rc::Rc::new(d);
        self.decls[node] = Some(d.clone());
        d
    }

    /// The slots of the property: the element it names, of a rule one more
    /// it may name
    fn declare(&self, d: &mut [Slot; 4], name: &str, value: &str, rule: bool) {
        let value = trim_space(value);
        if value == "inherit" {
            return;
        }
        let slots: &[usize] = match name {
            "marker" => &[0, 1, 2],
            "marker-start" => &[0],
            "marker-mid" => &[1],
            "marker-end" => &[2],
            "clip-path" => &[3],
            _ => &[],
        };
        for &slot in slots {
            let mut target = self.ids.get(svg_url_id(value).as_str()).copied();
            if let Some(t) = target {
                let n = &self.doc.nodes[t];
                if (slot < 3 && n.local_name() != "marker")
                    || (slot == 3
                        && (n.local_name() != "clipPath"
                            || trim_space(attribute(&n.attributes, "clipPathUnits").unwrap_or(""))
                                == "objectBoundingBox"))
                {
                    target = None;
                }
            }
            if !rule {
                d[slot] = Slot { set: true, nodes: Vec::new() };
            }
            if let Some(t) = target {
                with(&mut d[slot].nodes, t);
            }
        }
    }

    /// What a clip path costs each element it is read for and each shape it
    /// clips: 1 for each element in it, and the numbers and the closings of
    /// its d or its points, or of what a use in it shows
    fn clip_cost(&mut self, clip_path: NodeId) -> i64 {
        if let Some(cost) = self.clips[clip_path] {
            return cost;
        }
        let mut cost = 0;
        for &child in &self.doc.nodes[clip_path].children {
            let c = &self.doc.nodes[child];
            let shape = if c.local_name() == "use" {
                self.ids.get(href_of(&c.attributes).as_str()).copied()
            } else {
                Some(child)
            };
            let Some(shape) = shape else { continue };
            let own = self.own_cost(shape);
            cost += 1 + own.0 + own.1;
        }
        self.clips[clip_path] = Some(cost);
        cost
    }

    /// The cost of the element, in what it is drawn in: hidden or not, the
    /// cost of its clip paths for each shape, the markers it inherits, used
    /// or not, at a depth. A use of an element being drawn, or drawn again,
    /// costs nothing more, as it draws nothing. Past the room it stops, at
    /// room + 1
    fn of(&mut self, node: NodeId, hidden: bool, mut clip: i64, inherited: &Markers, used: bool, depth: usize) -> i64 {
        if depth > SVG_COST_DEPTH {
            return self.room + 1;
        }
        self.drawing.insert(node);
        let doc = self.doc;
        let n = &doc.nodes[node];
        let name = n.local_name();
        let own = self.own_cost(node);
        let mut cost = 20 + own.0;
        let d = self.decls_of(node);
        let hidden = hidden || (TEMPLATES.contains(&name) && !used);
        let markers: Markers = std::array::from_fn(|i| {
            if d[i].set {
                return d[i].nodes.clone();
            }
            let mut nodes = inherited[i].clone();
            for &m in &d[i].nodes {
                with(&mut nodes, m);
            }
            nodes
        });
        if !hidden {
            for &clip_path in &d[3].nodes {
                let c = self.clip_cost(clip_path);
                cost += c;
                clip = (clip + c).min(self.room + 1);
            }
            if SHAPES.contains(&name) {
                cost += clip;
            }
        }
        if name == "use"
            && cost <= self.room
            && let Some(&target) = self.ids.get(href_of(&n.attributes).as_str())
            && !self.drawing.contains(&target)
            && !self.reusing.contains(&target)
        {
            self.reusing.insert(target);
            cost += self.of(target, hidden, clip, &markers, true, depth + 1);
            self.reusing.remove(&target);
        }
        if !hidden && MARKED.contains(&name) {
            // Start and end once, mid at each vertex between: fewer than
            // the numbers and closings of a path, half the numbers of points
            let mid = match name {
                "line" => 0,
                "path" => own.0 + own.1,
                _ => own.0 / 2,
            };
            for (i, times) in [1, mid, 1].into_iter().enumerate() {
                for &marker in &markers[i] {
                    if cost > self.room || times == 0 || self.reusing.contains(&marker) {
                        continue;
                    }
                    self.reusing.insert(marker);
                    cost += times * self.of(marker, false, clip, &Default::default(), true, depth + 1);
                    self.reusing.remove(&marker);
                }
            }
        }
        for &child in &n.children {
            if cost > self.room {
                break;
            }
            cost += self.of(child, hidden, clip, &markers, false, depth + 1);
        }
        self.drawing.remove(&node);
        cost.min(self.room + 1)
    }
}

fn href_of(attributes: &[(String, String)]) -> String {
    let (mut href, mut found) = (String::new(), false);
    for (name, value) in attributes {
        let local = name.find(':').map_or(name.as_str(), |c| &name[c + 1..]);
        if name == "href" || (!found && local == "href") {
            href = value.clone();
            found = true;
        }
    }
    let href = trim_space(&href);
    if href.len() > 1 && href.starts_with('#') { href[1..].to_string() } else { String::new() }
}

fn svg_numbers(text: &str) -> i64 {
    let b = text.as_bytes();
    let digit = |i: usize| i < b.len() && b[i].is_ascii_digit();
    let (mut n, mut i) = (0, 0);
    while i < b.len() {
        if !digit(i) && !(b[i] == b'.' && digit(i + 1)) {
            i += 1;
            continue;
        }
        n += 1;
        while digit(i) {
            i += 1;
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while digit(i) {
                i += 1;
            }
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            let mut j = i + 1;
            if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                j += 1;
            }
            if digit(j) {
                i = j;
                while digit(i) {
                    i += 1;
                }
            }
        }
    }
    n
}
