//! PDFjet in Rust: accessible PDFs from JSON, tagged for screen readers
//! (PDF/UA-1) and ready for archiving (PDF/A-3a), every one. A document is
//! the JSON of npm/README.md; `flow::write_json` draws it:
//!
//! ```no_run
//! use pdfjet::flow::write_json;
//! use pdfjet::pdf::{PdfOptions, joined};
//! use std::collections::HashMap;
//! use std::sync::Arc;
//!
//! let doc = br#"{"title": "Hello", "language": "en-US", "content": [{"heading": "Hello", "level": 1}]}"#;
//! let fonts = |name: &str| -> Result<Arc<[u8]>, String> {
//!     let family = name.split('-').next().unwrap();
//!     std::fs::read(format!("fonts/{family}/{name}.otf")).map(Into::into).map_err(|e| e.to_string())
//! };
//! let none = HashMap::new();
//! let pieces = write_json(doc, &none, &HashMap::new(), &fonts, &HashMap::new(), PdfOptions::default()).unwrap();
//! std::fs::write("hello.pdf", joined(pieces)).unwrap();
//! ```
//!
//! The same engine compiled to WebAssembly is the npm package
//! `@pdfjet/core` (src/wasm.rs, npm/).

pub mod bar_chart;
pub mod barcode;
pub mod base64;
pub mod bidi;
pub mod big_table;
pub mod builtin_faces;
pub mod bytes;
pub mod cff_subset;
pub mod characters;
pub mod color_names;
#[cfg(feature = "encryption")]
pub mod crypto;
pub mod decompressor;
#[cfg(feature = "encryption")]
mod decryptor;
pub mod draw;
pub mod draw_api;
pub mod draw_text;
pub mod editor;
#[cfg(feature = "encryption")]
pub mod encryption;
pub mod fastfloat;
pub mod flow;
pub mod font;
pub mod font_embedding;
pub mod gpos;
pub mod icc_profile;
pub mod image;
pub mod inflate;
pub mod kerning;
pub mod ligature;
pub mod limits;
pub mod line_breaking;
pub mod markdown;
pub mod markdown_parser;
pub mod markup;
pub mod otf;
pub mod page;
pub mod paragraph;
pub mod path;
pub mod pdf;
pub mod pdf_obj;
pub mod pdf_reader;
pub mod qrcode;
pub mod rect;
pub mod request;
#[cfg(feature = "encryption")]
pub mod saslprep;
#[cfg(feature = "encryption")]
mod saslprep_tables;
pub mod strings;
pub mod svg;
pub mod svg_cost;
pub mod svg_gradient;
pub mod svg_image;
pub mod svg_path_data;
pub mod table;
pub mod table_lines;
pub mod text_block;
pub mod text_frame;
pub mod text_line;
pub mod trig;
pub mod varfont;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
pub mod xml_parser;
