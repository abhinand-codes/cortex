import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError } from '@/lib/api';
import { streamChat } from '@/lib/sse';
import type { Source, Turn } from '@/types';

/**
 * What the model is doing, in the order it happens. The gap between `reading` and `writing`
 * is the honest one: on a CPU it can be many seconds while the model works through the
 * retrieved passages, so the page says so instead of showing a bare spinner.
 */
export type Phase = 'retrieving' | 'reading' | 'writing' | 'done' | 'error' | 'stopped';

export interface Exchange {
    id: string;
    question: string;
    answer: string;
    sources: Source[];
    phase: Phase;
    error: string | null;
    /** The model could not be reached at all, as opposed to failing partway. */
    modelDown: boolean;
    startedAt: number;
    sourcesAt: number | null;
    firstTokenAt: number | null;
    endedAt: number | null;
    totalTokens: number | null;
}

const HISTORY_EXCHANGES = 3;

export function isActive(exchange: Exchange): boolean {
    return exchange.phase === 'retrieving' || exchange.phase === 'reading' || exchange.phase === 'writing';
}

export function useChat() {
    const [exchanges, setExchanges] = useState<Exchange[]>([]);
    const controller = useRef<AbortController | null>(null);
    const latest = useRef<Exchange[]>([]);
    const counter = useRef(0);

    useEffect(() => {
        latest.current = exchanges;
    }, [exchanges]);

    useEffect(() => () => controller.current?.abort(), []);

    const patch = useCallback((id: string, change: (exchange: Exchange) => Partial<Exchange>) => {
        setExchanges((current) =>
            current.map((exchange) => (exchange.id === id ? { ...exchange, ...change(exchange) } : exchange)),
        );
    }, []);

    const send = useCallback(
        async (question: string) => {
            const text = question.trim();

            if (!text || latest.current.some(isActive)) return;

            const id = `exchange-${(counter.current += 1)}`;
            const history: Turn[] = latest.current
                .filter((exchange) => exchange.phase === 'done')
                .slice(-HISTORY_EXCHANGES)
                .flatMap((exchange) => [
                    { role: 'user' as const, content: exchange.question },
                    { role: 'assistant' as const, content: exchange.answer },
                ]);

            const abort = new AbortController();
            controller.current = abort;

            setExchanges((current) => [
                ...current,
                {
                    id,
                    question: text,
                    answer: '',
                    sources: [],
                    phase: 'retrieving',
                    error: null,
                    modelDown: false,
                    startedAt: Date.now(),
                    sourcesAt: null,
                    firstTokenAt: null,
                    endedAt: null,
                    totalTokens: null,
                },
            ]);

            try {
                await streamChat(
                    text,
                    history,
                    {
                        onSources: (sources) =>
                            patch(id, () => ({
                                sources,
                                sourcesAt: Date.now(),
                                phase: sources.length > 0 ? 'reading' : 'writing',
                            })),
                        onToken: (delta) =>
                            patch(id, (exchange) => ({
                                answer: exchange.answer + delta,
                                phase: 'writing',
                                firstTokenAt: exchange.firstTokenAt ?? Date.now(),
                            })),
                        onDone: (totalTokens) => patch(id, () => ({ phase: 'done', totalTokens, endedAt: Date.now() })),
                        onError: (message) =>
                            patch(id, () => ({ phase: 'error', error: message, endedAt: Date.now() })),
                    },
                    abort.signal,
                );

                patch(id, (exchange) => (isActive(exchange) ? { phase: 'done', endedAt: Date.now() } : {}));
            } catch (error) {
                if ((error as Error).name === 'AbortError') {
                    patch(id, () => ({ phase: 'stopped', endedAt: Date.now() }));
                    return;
                }

                const down = error instanceof ApiError && error.status === 503;

                patch(id, () => ({
                    phase: 'error',
                    modelDown: down,
                    error: error instanceof Error ? error.message : 'Something went wrong.',
                    endedAt: Date.now(),
                }));
            }
        },
        [patch],
    );

    const stop = useCallback(() => controller.current?.abort(), []);

    const reset = useCallback(() => {
        controller.current?.abort();
        setExchanges([]);
    }, []);

    /** Asks the last question again, replacing the failed attempt. */
    const retry = useCallback(() => {
        const last = latest.current[latest.current.length - 1];

        if (!last) return;

        setExchanges((current) => current.slice(0, -1));
        void send(last.question);
    }, [send]);

    return { exchanges, busy: exchanges.some(isActive), send, stop, reset, retry };
}
