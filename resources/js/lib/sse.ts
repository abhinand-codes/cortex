import { ApiError, failure } from '@/lib/api';
import type { Source, Turn } from '@/types';

export interface ChatHandlers {
    onSources: (sources: Source[]) => void;
    onToken: (delta: string) => void;
    onDone: (totalTokens: number) => void;
    onError: (message: string) => void;
}

/**
 * Reads Cortex's chat stream. It uses fetch and not EventSource because the question is a
 * POST. Events are `event: name` / `data: json` pairs separated by a blank line.
 */
export async function streamChat(
    question: string,
    history: Turn[],
    handlers: ChatHandlers,
    signal: AbortSignal,
): Promise<void> {
    const response = await fetch('/api/chat', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'text/event-stream' },
        body: JSON.stringify({ question, history }),
        signal,
    });

    if (!response.ok) throw await failure(response);

    if (!response.body) throw new ApiError(response.status, 'The browser could not read the response stream.');

    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    for (;;) {
        const { done, value } = await reader.read();

        if (done) break;

        buffer += decoder.decode(value, { stream: true });

        const blocks = buffer.split(/\r?\n\r?\n/);
        buffer = blocks.pop() ?? '';

        for (const block of blocks) dispatch(block, handlers);
    }

    if (buffer.trim()) dispatch(buffer, handlers);
}

export function parseBlock(block: string): { event: string; data: unknown } | null {
    let event = 'message';
    const data: string[] = [];

    for (const line of block.split(/\r?\n/)) {
        if (line.startsWith(':')) continue;
        if (line.startsWith('event:')) event = line.slice(6).trim();
        else if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));
    }

    if (data.length === 0) return null;

    try {
        return { event, data: JSON.parse(data.join('\n')) };
    } catch {
        return null;
    }
}

function text(value: unknown, fallback: string): string {
    return typeof value === 'string' ? value : fallback;
}

function dispatch(block: string, handlers: ChatHandlers): void {
    const parsed = parseBlock(block);

    if (!parsed) return;

    const data = parsed.data as Record<string, unknown>;

    if (parsed.event === 'sources') handlers.onSources(parsed.data as Source[]);
    else if (parsed.event === 'token') handlers.onToken(text(data.delta, ''));
    else if (parsed.event === 'done') handlers.onDone(Number(data.total_tokens ?? 0));
    else if (parsed.event === 'error') handlers.onError(text(data.message, 'Something went wrong.'));
}
