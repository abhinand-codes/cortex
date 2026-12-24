import { afterEach, describe, expect, it, vi } from 'vite-plus/test';
import { ApiError } from '@/lib/api';
import { parseBlock, streamChat, type ChatHandlers } from '@/lib/sse';

function handlers() {
    const seen: string[] = [];
    const events: ChatHandlers = {
        onSources: (sources) => seen.push(`sources:${sources.length}`),
        onToken: (delta) => seen.push(`token:${delta}`),
        onDone: (tokens) => seen.push(`done:${tokens}`),
        onError: (message) => seen.push(`error:${message}`),
    };

    return { seen, events };
}

/** A fetch response whose body arrives in the given pieces, the way a real stream does. */
function respond(pieces: string[], init: ResponseInit = { status: 200 }) {
    const encoder = new TextEncoder();
    const body = new ReadableStream<Uint8Array>({
        start(controller) {
            for (const piece of pieces) controller.enqueue(encoder.encode(piece));
            controller.close();
        },
    });

    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(body, init)));
}

afterEach(() => vi.unstubAllGlobals());

describe('parseBlock', () => {
    it('reads the event name and JSON payload', () => {
        expect(parseBlock('event: token\ndata: {"delta":"Hi"}')).toEqual({ event: 'token', data: { delta: 'Hi' } });
    });

    it('ignores comment lines, such as the keep-alive', () => {
        expect(parseBlock(': keep-alive\nevent: done\ndata: {"total_tokens":3}')?.event).toBe('done');
    });

    it('returns null for a block with no data or bad JSON', () => {
        expect(parseBlock(': just a comment')).toBeNull();
        expect(parseBlock('event: token\ndata: {not json')).toBeNull();
    });
});

describe('streamChat', () => {
    it('delivers sources, tokens and done in order', async () => {
        const { seen, events } = handlers();

        respond([
            'event: sources\ndata: [{"n":1}]\n\n',
            'event: token\ndata: {"delta":"Foxes "}\n\nevent: token\ndata: {"delta":"hunt."}\n\n',
            'event: done\ndata: {"total_tokens":42}\n\n',
        ]);

        await streamChat('q', [], events, new AbortController().signal);

        expect(seen).toEqual(['sources:1', 'token:Foxes ', 'token:hunt.', 'done:42']);
    });

    it('reassembles an event that is split across network chunks', async () => {
        const { seen, events } = handlers();

        respond(['event: tok', 'en\ndata: {"delta":"Hel', 'lo"}\n', '\nevent: done\ndata: {"total_tokens":1}\n\n']);

        await streamChat('q', [], events, new AbortController().signal);

        expect(seen).toEqual(['token:Hello', 'done:1']);
    });

    it('handles Windows line endings', async () => {
        const { seen, events } = handlers();

        respond(['event: token\r\ndata: {"delta":"ok"}\r\n\r\n']);

        await streamChat('q', [], events, new AbortController().signal);

        expect(seen).toEqual(['token:ok']);
    });

    it('does not lose the last event when the stream ends without a blank line', async () => {
        const { seen, events } = handlers();

        respond(['event: token\ndata: {"delta":"tail"}']);

        await streamChat('q', [], events, new AbortController().signal);

        expect(seen).toEqual(['token:tail']);
    });

    it('passes an error event through', async () => {
        const { seen, events } = handlers();

        respond(['event: error\ndata: {"message":"The model stopped responding."}\n\n']);

        await streamChat('q', [], events, new AbortController().signal);

        expect(seen).toEqual(['error:The model stopped responding.']);
    });

    it('turns a 503 into an ApiError carrying the server message', async () => {
        const { events } = handlers();

        respond(['{"message":"Cortex could not reach Ollama."}'], {
            status: 503,
            headers: { 'Content-Type': 'application/json' },
        });

        const failure = await streamChat('q', [], events, new AbortController().signal).catch((error) => error);

        expect(failure).toBeInstanceOf(ApiError);
        expect(failure.status).toBe(503);
        expect(failure.message).toBe('Cortex could not reach Ollama.');
    });

    it('surfaces the first validation message for a 422', async () => {
        const { events } = handlers();

        respond(['{"message":"x","errors":{"question":["The question field is required."]}}'], {
            status: 422,
            headers: { 'Content-Type': 'application/json' },
        });

        const failure = await streamChat('', [], events, new AbortController().signal).catch((error) => error);

        expect(failure.message).toBe('The question field is required.');
    });
});
