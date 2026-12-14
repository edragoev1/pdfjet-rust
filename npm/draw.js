// @pdfjet/core/draw in Node, Deno and browsers: the classes of drawing.js,
// the module loaded at the first PDF.create(), or by init() before it.
import { init } from "./index.js";
import { ready, restarted } from "./core.js";
import { setLoader } from "./drawing.js";

setLoader(async () => {
    if (restarted()) await restarted();
    if (!ready()) await init();
});

export { init };
export {
    PDF, Font, Page, TextLine, TextBlock, Rect, Line, Image, BigTable, Barcode, QRCode, ErrorCorrectionLevel,
    Path, Point, CapStyle, JoinStyle, SVGImage, Table, Cell, Border,
    Color, Letter, Legal, A3, A4, A5, Compliance, Alignment, StructElem, PdfjetError,
} from "./drawing.js";
export { prepareFont, PreparedFont } from "./core.js";
