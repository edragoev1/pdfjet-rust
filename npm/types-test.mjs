// types-test.mjs: index.d.ts checked by tsc. Each document of
// ../../json-examples typed as a Document, as a user writes it in
// TypeScript, must compile, and so must the options of sign(); each case of
// WRONG and WRONG_SIGN must not.
//
//   node types-test.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const examples = path.join(here, "../json-examples");
const tsc = process.env.TSC ?? path.join(here, "node_modules/.bin/tsc");
if (!fs.existsSync(tsc)) {
    console.error(`no TypeScript at ${tsc}: run npm install in npm/ first, or set TSC`);
    process.exit(1);
}
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-types-"));
fs.copyFileSync(path.join(here, "index.d.ts"), path.join(work, "index.d.ts"));

const head = `import { pdf, type Document } from "./index.js";\n`;
let ts = head;
for (const f of fs.readdirSync(examples).filter((f) => f.endsWith(".json"))) {
    ts += `export const ${f.slice(0, -5).replace(/\W/g, "_")}: Document = ${fs.readFileSync(path.join(examples, f), "utf8")};\n`;
}
// Lists numbered from their start, apart by their itemSpace
ts += `export const calendar: Document = { title: "t", language: "en", styles: { table: { headerSize: 11, headerAlign: "center" }, columns: { spaceAfter: 22 } }, content: [{ columns: [{ content: [{ table: { header: ["a"], rows: [["1"]], columns: [{ width: 1, background: "#f3f5f8" }], rowHeight: 16 } }] }, { content: [{ table: { header: ["b"], rows: [["2"]], rowHeight: 16 } }] }] }, { table: { header: ["c"], rows: [["3"]], rowHeight: "fill" } }, { pageBreak: true, page: { size: "Tabloid", orientation: "landscape" } }, { image: "x", alt: "x", fit: "page", turnPage: true }, { barcode: "x", type: "qr", alt: "x", errorCorrection: "H" }, { paragraph: "x", maxLines: 1 }, { table: { header: ["d"], rows: [["4"]], large: true } }] };\n`;
ts += `export const lists: Document = { title: "t", language: "en", styles: { list: { itemSpace: 6 } }, content: [{ list: ["a"], numbered: true, start: 4 }, { list: ["b"], itemSpace: 12 }] };\n`;
ts += `export const p: Promise<Uint8Array<ArrayBuffer>> = pdf("{}", { images: { logo: new Uint8Array(1) }, fonts: { a: new Uint8Array(1), b: { bold: new ArrayBuffer(1) } } });\n`;
// Signing: a key, a signer of a key service, each level, the validation data
ts += `import { sign, type SignOptions } from "./index.js";\n`;
ts += `export const s1: Promise<Uint8Array<ArrayBuffer>> = sign(new Uint8Array(1), { certificates: "pem", key: "pem", reason: "r", location: "l", contactInfo: "c", field: "F", page: 0, position: [72, 600, 200, 50], signingTime: new Date(), digest: "SHA-384" });\n`;
ts += `export const s2: SignOptions = { certificates: [new Uint8Array(1), "pem"], signer: async (data, hash) => new Uint8Array(hash === "SHA-256" ? data.length : 0), rsaPss: true, timeStamp: { url: "https://tsa.example", username: "u", password: "p", timeout: 0 }, level: "B-LTA", validation: { certificates: "pem", ocspResponses: [new Uint8Array(1)], crls: [new ArrayBuffer(1)], fetching: false, timeout: 1000 } };\n`;
ts += `export const s3: Promise<Uint8Array<ArrayBuffer>> = pdf("{}", { sign: { certificates: "pem", key: "pem", timeStamp: async (request) => request, level: "B-T" } });\n`;

const base = `{ title: "t", language: "en", content: [`;
const WRONG = {
    "no-title": `{ language: "en", content: [{ paragraph: "x" }] }`,
    "no-language": `{ title: "t", content: [{ paragraph: "x" }] }`,
    "image-without-alt": `${base}{ image: "logo" }] }`,
    "alt-and-decorative": `${base}{ image: "logo", alt: "a", decorative: true }] }`,
    "barcode-without-alt": `${base}{ barcode: "x", type: "qr" }] }`,
    "barcode-type": `${base}{ barcode: "x", type: "code39", alt: "a" }] }`,
    "table-without-header": `${base}{ table: { rows: [] } }] }`,
    "widths-mixed": `${base}{ table: { columns: [{ width: 1 }, {}], header: ["a", "b"], rows: [] } }] }`,
    "page-break-in-column": `${base}{ columns: [{ content: [{ pageBreak: true }] }, { content: [] }] }] }`,
    "level-7": `${base}{ heading: "h", level: 7 }] }`,
    "page-size": `{ title: "t", language: "en", page: { size: "B5" }, content: [{ paragraph: "x" }] }`,
    "underline": `${base}{ paragraph: [{ text: "x", underline: true }] }] }`,
    "style-name": `{ title: "t", language: "en", styles: { caption: {} }, content: [{ paragraph: "x" }] }`,
    "start-not-numbered": `${base}{ list: ["a"], start: 4 }] }`,
    "start-text": `${base}{ list: ["a"], numbered: true, start: "4" }] }`,
    "item-space-in-body": `{ title: "t", language: "en", styles: { body: { itemSpace: 6 } }, content: [{ paragraph: "x" }] }`,
};
const compiles = (name, source) => {
    fs.writeFileSync(path.join(work, `${name}.ts`), source);
    try {
        execFileSync(tsc, ["--noEmit", "--strict", "--target", "es2022", "--module", "nodenext", "--moduleResolution", "nodenext", path.join(work, `${name}.ts`)], { stdio: "pipe" });
        return [true, ""];
    } catch (e) {
        return [false, String(e.stdout)];
    }
};
let failed = 0;
const [ok, why] = compiles("examples", ts);
ok ? console.log("PASS  the examples compile") : (console.log(`FAIL  the examples:\n${why}`), failed++);
// The types in each place they are used, without skipLibCheck: Node's
// alone (no DOM: no WebAssembly, CryptoKey only a value) and the DOM's;
// and the PDF's bytes taken by a Response and a Blob with no cast, which a
// plain Uint8Array is not since TypeScript 5.7 (1.0.5)
const node = ["--types", "node", "--typeRoots", path.join(here, "node_modules/@types")];
const places = {
    "node-without-dom": [["--lib", "es2023", ...node], "export const r = async () => new Response(await p);\n"],
    "dom": [["--lib", "es2023,dom"], "export const r = async () => [new Response(await p), new Blob([await p])];\n"],
};
for (const [name, [flags, use]] of Object.entries(places)) {
    const file = path.join(work, `${name}.ts`);
    fs.writeFileSync(file, `import { pdf } from "./index.js";\nconst p = pdf("{}");\n${use}`);
    try {
        execFileSync(tsc, ["--noEmit", "--strict", "--target", "es2022", "--module", "nodenext", ...flags, file],
            { stdio: "pipe" });
        console.log(`PASS  ${name}: the types compile, the bytes taken as they are`);
    } catch (e) {
        console.log(`FAIL  ${name}:\n${String(e.stdout)}`);
        failed++;
    }
}
for (const [name, doc] of Object.entries(WRONG)) {
    const [ok] = compiles(name, `${head}export const d: Document = ${doc};\n`);
    ok ? (console.log(`FAIL  ${name}: compiles`), failed++) : console.log(`PASS  ${name}: a type error`);
}
const WRONG_SIGN = {
    "sign-level": `{ certificates: "pem", key: "pem", level: "B-LTV" }`,
    "sign-digest": `{ certificates: "pem", key: "pem", digest: "SHA-1" }`,
    "sign-without-certificates": `{ key: "pem" }`,
    "sign-position": `{ certificates: "pem", key: "pem", page: 0, position: [1, 2, 3] }`,
    "sign-signing-time": `{ certificates: "pem", key: "pem", signingTime: "2026-12-07" }`,
    "sign-validation": `{ certificates: "pem", key: "pem", validation: { ocsp: [] } }`,
};
for (const [name, options] of Object.entries(WRONG_SIGN)) {
    const [ok] = compiles(name, `import type { SignOptions } from "./index.js";\nexport const s: SignOptions = ${options};\n`);
    ok ? (console.log(`FAIL  ${name}: compiles`), failed++) : console.log(`PASS  ${name}: a type error`);
}
fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? "All pass." : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
