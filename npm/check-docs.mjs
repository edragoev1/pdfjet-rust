// check-docs.mjs: the samples of llms.txt and README.md run against this
// package, as check-llms.sh runs those of the other ports: each ```js block
// that imports "@pdfjet/core" and makes a PDF, in a folder of its own with
// the logo of ../../json-examples; each PDF it writes checked by veraPDF as
// PDF/A-3a and PDF/UA-1. A block that needs files of your own (fonts,
// images other than the logo) is not run: its name says so.
//
//   ./build.sh && node check-docs.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-docs-"));
// @pdfjet/core as npm installs it, once for all the samples, so that what
// a sample reads of the package, @pdfjet/core/fonts/..., is found as a
// user's program finds it
fs.mkdirSync(path.join(work, "node_modules/@pdfjet"), { recursive: true });
fs.symlinkSync(here, path.join(work, "node_modules/@pdfjet/core"));
fs.writeFileSync(path.join(work, "package.json"), '{ "type": "module" }\n');
let failed = 0;
let ran = 0;
for (const file of ["llms.txt", "README.md"]) {
    const text = fs.readFileSync(path.join(here, file), "utf8");
    const blocks = [...text.matchAll(/```js\n([\s\S]*?)```/g)].map((m) => m[1]);
    for (const [i, block] of blocks.entries()) {
        const name = `${file}#${i + 1}`;
        // Run: a block that imports the package and writes a PDF, or shows a
        // refusal; not those of a Worker, a browser, or files of your own
        const runnable = block.includes('from "@pdfjet/core"') && /writeFile\(|PdfjetError\)\) throw/.test(block) && !/Brand-|IBMPlexSansJP|export default|init\(/.test(block);
        if (!runnable) {
            console.log(`SKIP  ${name}: a Worker, a browser, or files of your own`);
            continue;
        }
        ran++;
        const dir = path.join(work, `${file}-${i + 1}`);
        fs.mkdirSync(dir);
        fs.copyFileSync(path.join(here, "../json-examples/logo.svg"), path.join(dir, "logo.svg"));
        // The fonts of the samples in Hebrew and Arabic, as a user downloads them
        for (const family of ["IBMPlexSansArabic", "IBMPlexSansHebrew"]) {
            const folder = path.join(here, "../testdata/fonts", family);
            for (const otf of fs.readdirSync(folder).filter((f) => f.endsWith(".otf"))) {
                fs.copyFileSync(path.join(folder, otf), path.join(dir, otf));
            }
        }
        fs.writeFileSync(path.join(dir, "sample.mjs"), block);
        let out;
        try {
            out = execFileSync("node", ["sample.mjs"], { cwd: dir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
        } catch (e) {
            failed++;
            console.log(`FAIL  ${name}: ${String(e.stderr).trim().split("\n").slice(-3).join(" ")}`);
            continue;
        }
        const pdfs = fs.readdirSync(dir).filter((f) => f.endsWith(".pdf"));
        if (pdfs.length === 0) {
            // A refusal: its message printed, as the comment of the block has it
            const said = block.match(/\/\/ (.+)$/m)?.[1];
            if (said && out.trim() === said.trim()) {
                console.log(`PASS  ${name}: ${out.trim()}`);
            } else {
                failed++;
                console.log(`FAIL  ${name}: printed "${out.trim()}", the comment says "${said}"`);
            }
            continue;
        }
        for (const p of pdfs) {
            for (const flavour of ["3a", "ua1"]) {
                let v = "";
                try {
                    v = execFileSync("verapdf", ["--flavour", flavour, "--format", "text", path.join(dir, p)], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
                } catch (e) {
                    v = e.stdout ?? "";
                }
                if (v.startsWith("PASS")) {
                    console.log(`PASS  ${name}: ${p}, veraPDF ${flavour}`);
                } else {
                    failed++;
                    console.log(`FAIL  ${name}: ${p}, veraPDF ${flavour}: ${v.split("\n")[0]}`);
                }
            }
        }
    }
}
fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? `All pass (${ran} samples run).` : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
