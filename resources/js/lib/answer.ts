/**
 * Turns the model's text into structure the page can render safely: paragraphs, bullet lists,
 * and inline runs of text, bold, code and citation markers. It deliberately supports only what
 * the answering prompt produces, and nothing it parses is ever treated as HTML.
 */

export type Inline =
    | { kind: 'text'; text: string }
    | { kind: 'bold'; text: string }
    | { kind: 'code'; text: string }
    | { kind: 'cite'; n: number };

export type Block = { kind: 'paragraph'; inline: Inline[] } | { kind: 'list'; items: Inline[][] };

const BULLET = /^\s*(?:[-*•]|\d+[.)])\s+(.*)$/;
const INLINE = /\*\*([^*\n]+)\*\*|`([^`\n]+)`|\[(\d{1,2})\]/g;

/**
 * While text is still arriving, a marker can be cut off mid-way ("...night [1" or "...night ["),
 * which would flash as literal brackets. Hold back a dangling partial marker until it completes.
 */
export function withoutDanglingMarker(text: string): string {
    return text.replace(/\[\d{0,2}$/, '');
}

export function parseInline(text: string): Inline[] {
    const runs: Inline[] = [];
    let last = 0;

    for (const match of text.matchAll(INLINE)) {
        const at = match.index ?? 0;

        if (at > last) runs.push({ kind: 'text', text: text.slice(last, at) });

        if (match[1] !== undefined) runs.push({ kind: 'bold', text: match[1] });
        else if (match[2] !== undefined) runs.push({ kind: 'code', text: match[2] });
        else runs.push({ kind: 'cite', n: Number(match[3]) });

        last = at + match[0].length;
    }

    if (last < text.length) runs.push({ kind: 'text', text: text.slice(last) });

    return runs;
}

export function parseAnswer(text: string): Block[] {
    const blocks: Block[] = [];

    for (const chunk of text.trim().split(/\n{2,}/)) {
        if (!chunk.trim()) continue;

        const lines = chunk.split('\n');
        let paragraph: string[] = [];
        let items: Inline[][] = [];

        const flushParagraph = () => {
            if (paragraph.length > 0) blocks.push({ kind: 'paragraph', inline: parseInline(paragraph.join(' ')) });
            paragraph = [];
        };

        const flushList = () => {
            if (items.length > 0) blocks.push({ kind: 'list', items });
            items = [];
        };

        for (const line of lines) {
            const bullet = BULLET.exec(line);

            if (bullet) {
                flushParagraph();
                items.push(parseInline(bullet[1]));
            } else {
                flushList();
                paragraph.push(line.trim());
            }
        }

        flushParagraph();
        flushList();
    }

    return blocks;
}

/** Every distinct source number the answer cites, in order of first appearance. */
export function citedNumbers(text: string): number[] {
    const seen: number[] = [];

    for (const match of text.matchAll(/\[(\d{1,2})\]/g)) {
        const n = Number(match[1]);

        if (!seen.includes(n)) seen.push(n);
    }

    return seen;
}
