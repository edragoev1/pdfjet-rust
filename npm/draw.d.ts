// @pdfjet/core/draw: PDFs drawn object by object, with classes named and
// set as PDFjet's for Java and C#. Coordinates are points from the top left
// of the page. A preview: text lines and blocks, rectangles, lines and
// images so far.

import type { PreparedFont } from "./index.js";
export { PdfjetError, PreparedFont, prepareFont } from "./index.js";

/** Loads the WebAssembly module now, or another one (PDFjet Pro's); PDF.create() loads the core's if none is */
export function init(
    source?: string | URL | Response | ArrayBuffer | ArrayBufferView | WebAssembly.Module,
): Promise<void>;

/** A color: 0xRRGGBB, "#rrggbb", or a name such as "blue"; -1 or "none" for none */
export type ColorValue = number | string;

/** The colors by name, 0xRRGGBB, as Java's Color */
export declare const Color: { readonly none: -1; readonly transparent: -1 } & { readonly [name: string]: number };

/** A page size in points: [width, height] */
export type PageSize = readonly [number, number];
type Sizes = { readonly PORTRAIT: PageSize; readonly LANDSCAPE: PageSize };
export declare const Letter: Sizes;
export declare const Legal: Sizes;
export declare const A3: Sizes;
export declare const A4: Sizes;
export declare const A5: Sizes;

export type ComplianceValue = "PDF_A_3A_UA_1" | "PDF_UA_1";
/** PDF/A-3a with PDF/UA-1 (the default), or PDF/UA-1 alone */
export declare const Compliance: { readonly PDF_A_3A_UA_1: "PDF_A_3A_UA_1"; readonly PDF_UA_1: "PDF_UA_1" };

export type AlignmentValue = "left" | "center" | "right";
export declare const Alignment: { readonly LEFT: "left"; readonly CENTER: "center"; readonly RIGHT: "right" };

/** The structure type of text, which screen readers announce */
export type StructureType =
    | "P" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "Span" | "Em" | "Strong" | "Code"
    | "Title" | "Lbl" | "BlockQuote" | "Caption";
export declare const StructElem: {
    readonly P: "P"; readonly H1: "H1"; readonly H2: "H2"; readonly H3: "H3"; readonly H4: "H4";
    readonly H5: "H5"; readonly H6: "H6"; readonly SPAN: "Span"; readonly EM: "Em"; readonly STRONG: "Strong";
    readonly CODE: "Code"; readonly TITLE: "Title"; readonly LBL: "Lbl"; readonly BLOCK_QUOTE: "BlockQuote";
    readonly CAPTION: "Caption";
};

export interface PDFOptions {
    /** The title, which screen readers announce: PDF/UA needs one */
    title: string;
    /** The language of the document, "en-US" unless given */
    language?: string;
    compliance?: ComplianceValue;
}

/** A PDF being made: await PDF.create(options), draw on its pages, then complete() for its bytes */
export declare class PDF implements Disposable {
    private constructor();
    static create(options: PDFOptions): Promise<PDF>;
    /** The PDF's bytes; the PDF is let go */
    complete(): Uint8Array;
    /** The PDF let go without its bytes */
    close(): void;
    [Symbol.dispose](): void;
}

export interface BuiltInFontOptions {
    size?: number;
    /** 100 to 900; Plex Sans 100 to 700, Cascadia Mono 200 to 700 (beyond, the nearest) */
    weight?: number;
    /** Plex Sans: 85 to 100 percent */
    width?: number;
    /** Plex Sans only */
    italic?: boolean;
    /** The kerning of pairs such as AV and To: off unless true */
    kerning?: boolean;
}

export interface FontOptions {
    size?: number;
    kerning?: boolean;
}

/** A font of the PDF: "Plex Sans" or "Cascadia Mono" at any weight, built in; or the bytes of an .otf or a .ttf */
export declare class Font {
    constructor(pdf: PDF, family: "Plex Sans" | "Cascadia Mono", options?: BuiltInFontOptions);
    constructor(pdf: PDF, bytes: Uint8Array | ArrayBuffer | PreparedFont, options?: FontOptions);
    setSize(size: number): this;
    getSize(): number;
    setKernPairs(on: boolean): this;
    /** The width of the text in points, at the font's size or the size given */
    stringWidth(text: string, size?: number): number;
    getAscent(size?: number): number;
    getDescent(size?: number): number;
    getBodyHeight(size?: number): number;
}

/** A page of the PDF, Letter.PORTRAIT unless another size is given */
export declare class Page {
    constructor(pdf: PDF, pageSize?: PageSize);
    getWidth(): number;
    getHeight(): number;
}

/** Where a drawing ended: [x, y] */
export type Point = [number, number];

export interface TextLineOptions {
    x?: number;
    y?: number;
    fontSize?: number;
    textColor?: ColorValue;
    decorationColor?: ColorValue;
    underline?: boolean;
    strikeout?: boolean;
    language?: string;
    altDescription?: string;
    structureType?: StructureType;
    URIAction?: string;
    highlightColors?: Record<string, ColorValue>;
}

/** A line of text, its baseline at (x, y) */
export declare class TextLine {
    constructor(font: Font, text?: string, options?: TextLineOptions);
    setText(text: string): this;
    getText(): string;
    setFont(font: Font): this;
    setFontSize(size: number): this;
    setLocation(x: number, y: number): this;
    setTextColor(color: ColorValue): this;
    setDecorationColor(color: ColorValue): this;
    setUnderline(on?: boolean): this;
    setStrikeout(on?: boolean): this;
    /** The language of the text, if not the document's, for screen readers: "el", "bg" */
    setLanguage(language: string): this;
    setAltDescription(text: string): this;
    setStructureType(type: StructureType): this;
    /** Words drawn in colors of their own, { Everyone: Color.darkred }: as written, or a word in lower case */
    setHighlightColors(colors: Record<string, ColorValue>): this;
    /** A link: the text opens the URI */
    setURIAction(uri: string): this;
    getWidth(): number;
    /** Drawn: the end of the line, [x + its width, y] */
    drawOn(page: Page): Point;
}

export interface TextBlockOptions {
    x?: number;
    y?: number;
    fontSize?: number;
    width?: number;
    height?: number;
    padding?: number;
    lineSpacing?: number;
    textColor?: ColorValue;
    borderColor?: ColorValue;
    borderWidth?: number;
    cornerRadius?: number;
    textAlignment?: AlignmentValue;
    language?: string;
    structureType?: StructureType;
    underline?: boolean;
    strikeout?: boolean;
    highlightColors?: Record<string, ColorValue>;
}

/** A block of text wrapped to its width (500 unless set), with padding and a border if set */
export declare class TextBlock {
    constructor(font: Font, text?: string, options?: TextBlockOptions);
    setText(text: string): this;
    setFont(font: Font): this;
    setFontSize(size: number): this;
    setLocation(x: number, y: number): this;
    setSize(width: number, height: number): this;
    setWidth(width: number): this;
    /** The height, the lines that do not fit cut with "..."; 0 (the default) for as tall as its text */
    setHeight(height: number): this;
    setPadding(padding: number): this;
    setLineSpacing(spacing: number): this;
    setTextColor(color: ColorValue): this;
    setBorderColor(color: ColorValue): this;
    setBorderWidth(width: number): this;
    setCornerRadius(radius: number): this;
    setTextAlignment(alignment: AlignmentValue): this;
    setLanguage(language: string): this;
    setStructureType(type: StructureType): this;
    setUnderline(on?: boolean): this;
    setStrikeout(on?: boolean): this;
    /** Words drawn in colors of their own, { Everyone: Color.darkred }, matched ignoring case */
    setHighlightColors(colors: Record<string, ColorValue>): this;
    /** The height it is drawn, its lines and its padding */
    getHeight(): number;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): Point;
}

/** A rectangle: a border if a border color is set (0.5 points wide), filled if a fill color is */
export declare class Rect {
    constructor(x?: number, y?: number, width?: number, height?: number);
    setLocation(x: number, y: number): this;
    setSize(width: number, height: number): this;
    setBorderColor(color: ColorValue): this;
    setFillColor(color: ColorValue): this;
    setBorderWidth(width: number): this;
    setCornerRadius(radius: number): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): Point;
}

/** A straight line, 0.5 points wide and black unless set */
export declare class Line {
    constructor(x1?: number, y1?: number, x2?: number, y2?: number);
    setStartPoint(x: number, y: number): this;
    setEndPoint(x: number, y: number): this;
    setColor(color: ColorValue): this;
    setWidth(width: number): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): Point;
}

/** An image of the PDF, a PNG, a JPEG or a BMP, read once however often it is drawn */
export declare class Image {
    constructor(pdf: PDF, bytes: Uint8Array | ArrayBuffer);
    setLocation(x: number, y: number): this;
    /** Scaled by a factor, or by one for its width and another for its height */
    scaleBy(widthFactor: number, heightFactor?: number): this;
    setSize(width: number, height: number): this;
    getWidth(): number;
    getHeight(): number;
    /** What it shows, for screen readers: PDF/UA needs it */
    setAltDescription(text: string): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): Point;
}

/**
 * A table of any number of rows, drawn a row at a time on as many pages as it takes, its header at the top of
 * each. Fields too long for their columns wrap. As Java's BigTable:
 * new BigTable(pdf, headerFont, rowsFont, Letter.PORTRAIT).setTableData(header, rows).complete()
 */
export declare class BigTable {
    constructor(pdf: PDF, headerFont: Font, rowsFont: Font, pageSize?: PageSize);
    /** The header, and the rows, each an array of strings */
    setTableData(header: readonly string[], rows: readonly (readonly string[])[]): this;
    setLocation(x: number, y: number): this;
    setColumnWidths(...widths: number[]): this;
    setColumnWidthsInPercent(...percents: number[]): this;
    /** A column's alignment, its header's and its fields', the first column 0 */
    setTextAlignment(column: number, alignment: AlignmentValue): this;
    /** The columns of numbers aligned to the right */
    rightAlignNumbers(): this;
    /** The fonts of the characters the header's font and the rows' do not have */
    setFallbackFonts(header: Font | null, rows: Font | null): this;
    setPadding(padding: number): this;
    setVerticalPadding(padding: number): this;
    /** The backdrop of the header */
    setHeaderColor(color: ColorValue): this;
    /** The color of every other row */
    setShadingColor(color: ColorValue): this;
    setBorderColor(color: ColorValue): this;
    setBorderWidth(width: number): this;
    setVerticalLines(on: boolean): this;
    setTopLine(on: boolean): this;
    setBottomMargin(margin: number): this;
    /** The page the table starts on, at y, such as one with a title above it; the rest are new */
    setFirstPage(page: Page, y: number): this;
    /** Promises that every field fits its column on one line: none is measured for wrapping */
    setFieldsFit(): this;
    /**
     * The footer of each page, centered at its bottom, "{page}" and "{pages}" its number and their count:
     * "Page {page} of {pages}" in the header's font unless set; null or "" for none
     */
    setFooter(text: string | null, font?: Font | null): this;
    /** The size of the footer's text, the size of its font unless set */
    setFooterFontSize(size: number): this;
    /** The distance from the bottom of the page to the footer's baseline, the font's ascent unless set */
    setFooterOffset(offset: number): this;
    /** Drawn, on as many pages as it takes */
    complete(): void;
    /** The pages the table drew on, in order, setFirstPage's first: to draw a footer on each, say */
    getPages(): Page[];
    /** Where the last row ends, on the last page */
    getEndY(): number;
}
