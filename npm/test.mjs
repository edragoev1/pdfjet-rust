// test.mjs: @pdfjet/core in Node. The invoice of ../../json-examples written
// and checked by veraPDF, as PDF/A-3a and PDF/UA-1; the same PDF as the
// native engine's (json_pdf), its date and ID aside; a user's font, given
// as bytes, with its bold face; fonts as their makers ship them (CID-keyed,
// subroutines, TrueType); and what is refused, refused.
//
//   ./build.sh && node test.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { pdf, PdfjetError } from "./index.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const examples = path.join(here, "../json-examples");
// Fonts as their makers ship them (IBM Plex Sans JP, IBM Plex Sans), from
// a folder of PDFJET_WORLD_FONTS; without it those cases are left out
const world = process.env.PDFJET_WORLD_FONTS;
// The Hebrew and Arabic faces of the right to left case, in testdata
const testFonts = path.join(here, "../testdata/fonts");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-npm-"));
let failed = 0;
const pass = (name) => console.log(`PASS  ${name}`);
const fail = (name, why) => {
    console.log(`FAIL  ${name}: ${why}`);
    failed++;
};

function verapdf(name, file) {
    for (const flavour of ["3a", "ua1"]) {
        let out = "";
        try {
            out = execFileSync("verapdf", ["--flavour", flavour, "--format", "text", file], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
        } catch (e) {
            out = e.stdout ?? "";
        }
        out.startsWith("PASS") ? pass(`${name}: veraPDF ${flavour}`) : fail(`${name}: veraPDF ${flavour}`, out.split("\n")[0]);
    }
}

// The date and the document ID made the same, as wasm.mjs does
const same = (bytes) =>
    Buffer.from(bytes)
        .toString("latin1")
        .replace(/\/CreationDate <[0-9a-f]+>/, (m) => m.replace(/<[0-9a-f]+>/, (h) => `<${"0".repeat(h.length - 2)}>`))
        .replace(/<xmp:CreateDate>[^<]*</, "<xmp:CreateDate>0<")
        .replace(/uuid:[0-9a-f]{32}/g, `uuid:${"0".repeat(32)}`)
        .replace(/\/ID\[<[0-9a-f]{32}><[0-9a-f]{32}>\]/, "/ID[0]");

// 1. The invoice, against the native engine's
const invoice = fs.readFileSync(path.join(examples, "invoice-1042.json"), "utf8");
const logo = fs.readFileSync(path.join(examples, "logo.svg"));
const bytes = await pdf(invoice, { images: { logo } });
const file = path.join(work, "invoice-1042.pdf");
fs.writeFileSync(file, bytes);
verapdf("invoice-1042", file);
const native = path.join(work, "native.pdf");
execFileSync("cargo", ["run", "-q", "--release", "--example", "json_pdf", path.join(examples, "invoice-1042.json"), native], { cwd: path.join(here, "..") });
same(bytes) === same(fs.readFileSync(native)) ? pass("invoice-1042: the native engine's PDF") : fail("invoice-1042", "not the native engine's PDF");

// 2. The document as an object, a user's font with its bold face
const fonts = path.join(here, "../fonts");
const serif = {
    regular: fs.readFileSync(path.join(fonts, "IBMPlexSerif/IBMPlexSerif-Regular.otf")),
    bold: fs.readFileSync(path.join(fonts, "IBMPlexSerif/IBMPlexSerif-Bold.otf")),
};
const doc = {
    title: "A user's font",
    language: "en-CA",
    content: [
        { heading: "Fonts given as bytes", level: 1 },
        { paragraph: [{ text: "In Plex Sans, then " }, { text: "in the user's font", font: "myserif" }, { text: " and " }, { text: "in its bold", font: "myserif", bold: true }, { text: "." }] },
    ],
};
const user = path.join(work, "user-font.pdf");
fs.writeFileSync(user, await pdf(doc, { fonts: { myserif: serif } }));
verapdf("user-font", user);
const fontsUsed = execFileSync("pdffonts", [user], { encoding: "utf8" });
fontsUsed.includes("IBMPlexSerif-Regular") && fontsUsed.includes("IBMPlexSerif-Bold") ? pass("user-font: both faces embedded") : fail("user-font", fontsUsed);
const text = execFileSync("pdftotext", [user, "-"], { encoding: "utf8" });
text.includes("in the user's font and in its bold") ? pass("user-font: the text reads back") : fail("user-font", `text read back: ${text}`);

// 2a. The built-in faces: Plex Sans and Cascadia Mono upright. Plex Serif
// given from the package's fonts folder under its own name; Markdown's
// italic code drawn in Cascadia Mono upright; a font given by the name of a
// built-in one used in its place
const packaged = (name) => fs.readFileSync(path.join(here, "fonts", `${name}.otf`));
const plexSerif = { regular: packaged("IBMPlexSerif-Regular"), bold: packaged("IBMPlexSerif-Bold"), italic: packaged("IBMPlexSerif-Italic"), boldItalic: packaged("IBMPlexSerif-BoldItalic") };
const serifDoc = { title: "Plex Serif", language: "en-US", styles: { body: { font: "Plex Serif" } }, content: [{ heading: "In Plex Serif", level: 1 }, { paragraph: [{ text: "Regular, " }, { text: "italic", italic: true }, { text: ", " }, { text: "bold italic", bold: true, italic: true }] }] };
const serifFile = path.join(work, "plex-serif.pdf");
fs.writeFileSync(serifFile, await pdf(serifDoc, { fonts: { "Plex Serif": plexSerif } }));
verapdf("plex-serif", serifFile);
const serifFonts = execFileSync("pdffonts", [serifFile], { encoding: "utf8" });
["IBMPlexSerif-Regular", "IBMPlexSerif-Bold", "IBMPlexSerif-Italic", "IBMPlexSerif-BoldItalic"].every((f) => serifFonts.includes(f)) && !serifFonts.includes("IBMPlexSans")
    ? pass("plex-serif: given from @pdfjet/core/fonts, its faces embedded") : fail("plex-serif", serifFonts);
const code = path.join(work, "markdown-code.pdf");
fs.writeFileSync(code, await pdf({ title: "Code", language: "en-US", content: [{ markdown: "## Using `sign()`\n\nPlain `code`, *italic `code`*, ***bold italic `code`***.\n\n```\n  indented\n```" }] }));
verapdf("markdown-code", code);
const codeFonts = execFileSync("pdffonts", [code], { encoding: "utf8" });
codeFonts.includes("CascadiaMono-Regular") && codeFonts.includes("CascadiaMono-Bold") && !codeFonts.includes("CascadiaMono-Italic")
    ? pass("markdown-code: Cascadia Mono regular and bold, italic code upright") : fail("markdown-code", codeFonts);
const own = path.join(work, "own-mono.pdf");
fs.writeFileSync(own, await pdf({ title: "Own", language: "en-US", content: [{ paragraph: [{ text: "italic code", font: "Cascadia Mono", italic: true }] }] }, { fonts: { "Cascadia Mono": { italic: packaged("CascadiaMono-Italic") } } }));
execFileSync("pdffonts", [own], { encoding: "utf8" }).includes("CascadiaMono-Italic") ? pass("own-mono: a font given by a built-in name is used") : fail("own-mono", "not the given italic");

// 2b. Fonts as their makers ship them: CID-keyed CFF (Japanese), CFF with
// subroutines (IBM Plex as IBM ships it), TrueType (DejaVu, when the system
// has it); each embedded as a subset, its text read back
const shipped = !world ? [] : [
    ["jp", { regular: fs.readFileSync(path.join(world, "IBMPlexSansJP/IBMPlexSansJP-Regular.otf")), bold: fs.readFileSync(path.join(world, "IBMPlexSansJP/IBMPlexSansJP-Bold.otf")) }, "ja", "日本語のテキストと太字"],
    ["plex", fs.readFileSync(path.join(world, "../IBMPlexSans/IBMPlexSans-Regular.otf")), "en", "IBM Plex Sans as IBM ships it"],
];
const dejavu = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
if (fs.existsSync(dejavu)) shipped.push(["dejavu", fs.readFileSync(dejavu), "en", "DejaVu Sans, TrueType: Ελληνικά, Кириллица"]);
for (const [id, bytes, language, text] of shipped) {
    const file = path.join(work, `shipped-${id}.pdf`);
    const d = { title: `A font as shipped: ${id}`, language: "en-US", content: [{ paragraph: [{ text: "Before. " }, { text, font: id, language }] }] };
    fs.writeFileSync(file, await pdf(d, { fonts: { [id]: bytes } }));
    verapdf(`shipped-${id}`, file);
    const read = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" });
    read.includes(text) ? pass(`shipped-${id}: the text reads back`) : fail(`shipped-${id}`, `text read back: ${read}`);
}

// 2c. Right to left: Hebrew and Arabic paragraphs, a heading, a list, a
// column; veraPDF; and the text as written, in logical order, in the
// ActualText of the pieces of its lines (a copy and a screen reader read
// it), the alef of a lam-alef ligature kept
{
    const he = "טקסט בעברית עם מספרים 1,234.56 ו-PDF/UA (סוגריים).";
    const ar = "نص باللغة العربية مع أرقام ١٢٣ و 456 ولا إله.";
    const d = {
        title: "Right to left", language: "he", styles: { body: { font: "hebrew" } },
        content: [
            { heading: "כותרת בעברית", level: 1 },
            { paragraph: [{ text: he + " " }, { text: "מודגש", bold: true }, { text: " ו" }, { text: "קישור", link: "https://pdfjet.com" }, { text: "." }] },
            { paragraph: ar, font: "arabic", language: "ar" },
            { list: ["פריט ראשון", "פריט שני"] },
            { columns: [{ content: [{ paragraph: "English, left to right.", language: "en" }] }, { content: [{ paragraph: he }] }] },
            { table: { header: ["מספר", "תיאור"], rows: [["1", [{ text: "פריט עם " }, { text: "קישור", link: "https://pdfjet.com" }]], ["2", "English cell"]] } },
            { table: { header: ["FirstColumn", "SecondColumn"], rows: [["a", "b"]] } },
        ],
    };
    const fonts = {
        hebrew: { regular: fs.readFileSync(path.join(testFonts, "IBMPlexSansHebrew/IBMPlexSansHebrew-Regular.otf")), bold: fs.readFileSync(path.join(testFonts, "IBMPlexSansHebrew/IBMPlexSansHebrew-Bold.otf")) },
        arabic: fs.readFileSync(path.join(testFonts, "IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf")),
    };
    const file = path.join(work, "rtl.pdf");
    fs.writeFileSync(file, await pdf(d, { fonts }));
    verapdf("rtl", file);
    execFileSync("qpdf", ["--qdf", "--object-streams=disable", file, `${file}.qdf`]);
    const qdf = fs.readFileSync(`${file}.qdf`, "latin1");
    const actual = [...qdf.matchAll(/\/Span <<\/ActualText <([0-9a-fA-F]+)>>> BDC/g)].map((m) => Buffer.from(m[1], "hex").swap16().toString("utf16le").replace(/^\ufeff/, "")).join("|");
    // A document in Hebrew: its tables run from right to left, the first
    // column on the right
    const words = execFileSync("pdftotext", ["-bbox", file, "-"], { encoding: "utf8" });
    const xOf = (w) => Number(new RegExp(`xMin="([\\d.]+)"[^>]*>${w}<`).exec(words)?.[1]);
    xOf("FirstColumn") > xOf("SecondColumn") ? pass("rtl: the first column on the right") : fail("rtl", `FirstColumn at ${xOf("FirstColumn")}, SecondColumn at ${xOf("SecondColumn")}`);
    for (const want of ["כותרת בעברית", he, "מודגש", "קישור", ar, "תיאור", "פריט עם "]) {
        actual.includes(want) ? pass(`rtl: "${want.slice(0, 24)}" in logical order`) : fail("rtl", `"${want}" not in ${actual.slice(0, 300)}`);
    }
}

// 3. Refused, each in its words
async function refused(name, document, options, words) {
    try {
        await pdf(document, options);
        fail(name, "written, not refused");
    } catch (e) {
        if (name === "not-bytes") return e instanceof TypeError ? pass(`${name}: ${e.message}`) : fail(name, `${e}`);
        if (!(e instanceof PdfjetError)) return fail(name, `not a PdfjetError: ${e}`);
        e.message.includes(words) ? pass(`${name}: ${e.message}`) : fail(name, e.message);
    }
}
const italic = { ...doc, content: [{ paragraph: [{ text: "italic", font: "myserif", italic: true }] }] };
await refused("face-missing", italic, { fonts: { myserif: serif } }, 'the font "myserif" was given without its italic face');
await refused("font-not-given", doc, {}, 'the font "myserif" is not one of');
await refused("serif-not-built-in", serifDoc, {}, 'the font "Plex Serif" is not built into this module: give it in the fonts of the options, { "Plex Serif": { regular, bold, italic, boldItalic } }, from @pdfjet/core/fonts/IBMPlexSerif-*.otf');
await refused("not-a-font", doc, { fonts: { myserif: new TextEncoder().encode("not a font at all") } }, "The font file is not one PDFjet can read");
// 2d. A file attached, through the files of the options: read back whole
{
    const csv = new TextEncoder().encode("month,orders\n2026-01,135\n");
    const file = path.join(work, "attached.pdf");
    fs.writeFileSync(file, await pdf({ title: "Attached", language: "en", attachments: [{ file: "csv", name: "sales.csv", relationship: "Data" }], content: [{ paragraph: "With a CSV." }] }, { files: { csv } }));
    verapdf("attached", file);
    execFileSync("pdfdetach", ["-save", "1", "-o", `${file}.csv`, file]);
    Buffer.compare(fs.readFileSync(`${file}.csv`), Buffer.from(csv)) === 0 ? pass("attached: the file read back whole") : fail("attached", "not the same bytes");
}
await refused("needs-shaping", { title: "t", language: "hi", content: [{ paragraph: "हिन्दी में पाठ" }] }, {}, "needs shaping");
// The third trial's mistakes (7 December 2026), each told what to write
await refused("content-an-object", { title: "t", language: "en", content: { paragraph: "x" } }, {},
    'content: an array of elements, [{ "paragraph": "..." }], not one element');
await refused("two-elements", { title: "t", language: "en", content: [{ heading: "H", paragraph: "p" }] }, {},
    "content[0]: one element to an object, and this has heading and paragraph");
await refused("image-a-path", { title: "t", language: "en", content: [{ image: "./logo.svg", alt: "Logo" }] }, {},
    'no image "./logo.svg" was given: the element names the image');
await refused("columns-for-some", {
    title: "t", language: "en",
    content: [{ table: { columns: [{ width: 1 }], header: ["a", "b"], rows: [["1", "2"]] } }],
}, {}, "content[0].columns: 1 column, and a header of 2: give one for each column of the header, or none");
// A list of Markdown: each sub-list numbered or not as written, not as its list
{
    const file = path.join(work, "markdown-sub-lists.pdf");
    const md = "1. First\n   - bullet a\n2. Second\n\n- Top\n  1. number a\n";
    fs.writeFileSync(file, await pdf({ title: "Sub-lists", language: "en", content: [{ markdown: md }] }));
    verapdf("markdown-sub-lists", file);
    const read = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" }).replace(/\s+/g, " ");
    read.includes("1. First • bullet a 2. Second • Top 1. number a")
        ? pass("markdown-sub-lists: a bulleted sub-list of a numbered list, and a numbered one of a bulleted")
        : fail("markdown-sub-lists", read);
}
// "page": "A4" was ignored, and the page made Letter (a customer's trial, 7 December 2026)
await refused("page-a-string", { title: "t", language: "en", page: "A4", content: [{ paragraph: "x" }] }, {},
    'page: "A4" is not an object; the size goes in it: "page": { "size": "A4" }');
await refused("no-title", { language: "en", content: [{ paragraph: "x" }] }, {}, "needs its title");
await refused("image-not-given", invoice, {}, 'no image "logo" was given');
await refused("not-json", "{", {}, "not JSON");

// 4. The images and fonts of a document are not kept for the next, written
// or not (not-bytes gave the logo, then a font that is not bytes)
await refused("not-bytes", invoice, { images: { logo }, fonts: { myserif: "IBMPlexSerif-Regular.otf" } }, "");
await refused("images-let-go", invoice, {}, 'no image "logo" was given');

// 5. The engine stopped (a WebAssembly trap, as a panic of Rust is): the
// caller gets a PdfjetError that says it is PDFjet's fault, the instance is
// made anew of the same module, and the next pdf() works
{
    const { setModule, restarted } = await import("./core.js");
    const module = await WebAssembly.compile(fs.readFileSync(path.join(here, "pdfjet.wasm")));
    const real = await WebAssembly.instantiate(module, {});
    // The instance's exports, frozen, copied, with write_document trapping
    const trapping = {
        ...real.exports,
        write_document: () => {
            throw new WebAssembly.RuntimeError("unreachable");
        },
    };
    setModule({ exports: trapping }, module);
    const plain = { title: "After", language: "en", content: [{ paragraph: "Written after the engine stopped." }] };
    try {
        await pdf(plain);
        fail("engine-stopped", "written, not refused");
    } catch (e) {
        e instanceof PdfjetError && e.message.includes("PDFjet's engine stopped (unreachable)")
            && e.message.includes("The engine was started again, and the next pdf() works")
            ? pass(`engine-stopped: ${e.message}`)
            : fail("engine-stopped", `${e?.constructor?.name}: ${e?.message}`);
    }
    restarted() !== null ? pass("engine-stopped: a new instance is being made") : fail("engine-stopped", "none made");
    const after = await pdf(plain);
    const file = path.join(work, "after-stopped.pdf");
    fs.writeFileSync(file, after);
    verapdf("after-stopped", file);
}

fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? "All pass." : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
