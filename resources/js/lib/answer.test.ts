import { describe, expect, it } from 'vite-plus/test';
import { citedNumbers, parseAnswer, parseInline, withoutDanglingMarker } from '@/lib/answer';

describe('parseInline', () => {
    it('finds citation markers between runs of text', () => {
        expect(parseInline('Foxes hunt at night [1] and eat mice [2].')).toEqual([
            { kind: 'text', text: 'Foxes hunt at night ' },
            { kind: 'cite', n: 1 },
            { kind: 'text', text: ' and eat mice ' },
            { kind: 'cite', n: 2 },
            { kind: 'text', text: '.' },
        ]);
    });

    it('splits adjacent markers into separate citations', () => {
        expect(parseInline('Both agree [2][3]')).toEqual([
            { kind: 'text', text: 'Both agree ' },
            { kind: 'cite', n: 2 },
            { kind: 'cite', n: 3 },
        ]);
    });

    it('reads bold and code', () => {
        expect(parseInline('Use **HNSW** via `search()`')).toEqual([
            { kind: 'text', text: 'Use ' },
            { kind: 'bold', text: 'HNSW' },
            { kind: 'text', text: ' via ' },
            { kind: 'code', text: 'search()' },
        ]);
    });

    it('treats HTML as plain text, never as markup', () => {
        const runs = parseInline('<img src=x onerror=alert(1)> and <b>bold</b>');

        expect(runs).toEqual([{ kind: 'text', text: '<img src=x onerror=alert(1)> and <b>bold</b>' }]);
    });

    it('does not mistake brackets that are not citations', () => {
        expect(parseInline('array[index] and [see below] and [123]')).toEqual([
            { kind: 'text', text: 'array[index] and [see below] and [123]' },
        ]);
    });
});

describe('withoutDanglingMarker', () => {
    it('hides a marker that is still arriving', () => {
        expect(withoutDanglingMarker('mice at night [')).toBe('mice at night ');
        expect(withoutDanglingMarker('mice at night [1')).toBe('mice at night ');
        expect(withoutDanglingMarker('mice at night [12')).toBe('mice at night ');
    });

    it('keeps a marker once it is complete', () => {
        expect(withoutDanglingMarker('mice at night [1]')).toBe('mice at night [1]');
    });

    it('leaves ordinary text alone', () => {
        expect(withoutDanglingMarker('nothing to trim')).toBe('nothing to trim');
    });
});

describe('parseAnswer', () => {
    it('splits paragraphs on blank lines and joins soft line breaks', () => {
        const blocks = parseAnswer('First line\nsame paragraph.\n\nSecond paragraph.');

        expect(blocks).toHaveLength(2);
        expect(blocks[0]).toEqual({
            kind: 'paragraph',
            inline: [{ kind: 'text', text: 'First line same paragraph.' }],
        });
    });

    it('recognises bullet and numbered lists', () => {
        const blocks = parseAnswer('Steps:\n- embed [1]\n- index [2]\n\n1. one\n2. two');

        expect(blocks.map((block) => block.kind)).toEqual(['paragraph', 'list', 'list']);

        const list = blocks[1];

        expect(list.kind === 'list' && list.items).toHaveLength(2);
    });

    it('gives nothing for empty text', () => {
        expect(parseAnswer('')).toEqual([]);
        expect(parseAnswer('  \n\n ')).toEqual([]);
    });
});

describe('citedNumbers', () => {
    it('lists each cited source once, in order of first appearance', () => {
        expect(citedNumbers('a [2] b [1] c [2] d [3]')).toEqual([2, 1, 3]);
    });

    it('is empty when nothing is cited', () => {
        expect(citedNumbers('no markers here')).toEqual([]);
    });
});
