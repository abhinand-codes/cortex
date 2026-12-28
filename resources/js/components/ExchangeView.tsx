import { Check, Copy, TriangleAlert } from 'lucide-react';
import Icon from '@/components/Icon';
import { useEffect, useState } from 'react';
import Answer from '@/components/Answer';
import { isActive, type Exchange } from '@/hooks/useChat';
import { citedNumbers } from '@/lib/answer';
import { plural, seconds } from '@/lib/format';

function useNow(running: boolean): number {
    const [now, setNow] = useState(() => Date.now());

    useEffect(() => {
        if (!running) return;

        const timer = window.setInterval(() => setNow(Date.now()), 250);

        return () => window.clearInterval(timer);
    }, [running]);

    return now;
}

function Waiting({ exchange, model, now }: { exchange: Exchange; model: string; now: number }) {
    const searching = exchange.phase === 'retrieving';
    const elapsed = seconds(now - (exchange.sourcesAt ?? exchange.startedAt));
    const documents = new Set(exchange.sources.map((source) => source.document_name)).size;

    return (
        <div role="status" aria-live="polite">
            <p className="flex items-center gap-2.5 font-mono text-[12.5px] text-ink-2">
                <span aria-hidden className="gauge-working inline-block h-1.5 w-8" />
                {searching ? (
                    <span>Searching your library…</span>
                ) : (
                    <span>
                        Found {plural(exchange.sources.length, 'passage')} in {plural(documents, 'document')}.{' '}
                        <span className="text-ink">{model}</span> is reading them · {elapsed}
                    </span>
                )}
            </p>

            {!searching && (
                <div aria-hidden className="mt-4 space-y-3">
                    {['92%', '100%', '78%'].map((width) => (
                        <div key={width} className="skeleton h-3 rounded-sm" style={{ width }} />
                    ))}
                </div>
            )}
        </div>
    );
}

interface Props {
    exchange: Exchange;
    model: string;
    /** The source number lit up in the side panel, if this is the exchange the panel is showing. */
    activeSource: number | null;
    isCurrent: boolean;
    onCite: (n: number) => void;
    onHover: (n: number | null) => void;
    onShowSources: () => void;
    onRetry: () => void;
}

export default function ExchangeView({
    exchange,
    model,
    activeSource,
    isCurrent,
    onCite,
    onHover,
    onShowSources,
    onRetry,
}: Props) {
    const active = isActive(exchange);
    const now = useNow(active);
    const [copied, setCopied] = useState(false);

    const waiting = exchange.phase === 'retrieving' || (exchange.phase === 'reading' && exchange.answer === '');
    const cited = citedNumbers(exchange.answer);
    const finished = exchange.phase === 'done' || exchange.phase === 'stopped';
    const elapsed = exchange.endedAt ? seconds(exchange.endedAt - exchange.startedAt) : null;

    const copy = async () => {
        try {
            await navigator.clipboard.writeText(exchange.answer);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
        } catch {
            // Clipboard blocked; nothing useful to do.
        }
    };

    return (
        <article className="animate-[rise_0.25s_ease-out] border-t border-rule py-5 first:border-t-0 sm:grid sm:grid-cols-[3.5rem_minmax(0,1fr)] sm:gap-x-4">
            <h3 className="label mb-1.5 sm:mb-0 sm:pt-[0.3rem]">You</h3>
            <p className="text-[15px] font-semibold leading-snug text-ink">{exchange.question}</p>

            <h3 className="label mb-1.5 mt-5 sm:mb-0 sm:pt-[0.3rem]">Cortex</h3>
            <div className="mt-5 min-w-0" aria-busy={active}>
                {waiting && <Waiting exchange={exchange} model={model} now={now} />}

                {exchange.answer !== '' && (
                    <Answer
                        text={exchange.answer}
                        sources={exchange.sources}
                        streaming={exchange.phase === 'writing'}
                        activeSource={isCurrent ? activeSource : null}
                        onCite={onCite}
                        onHover={onHover}
                    />
                )}

                {exchange.phase === 'stopped' && (
                    <p className="mt-3 font-mono text-[12px] text-ink-3">Stopped. What was written so far is above.</p>
                )}

                {exchange.phase === 'error' && (
                    <div role="alert" className="mt-3 rounded-sm border border-bad/50 bg-bad-wash px-3 py-3">
                        <p className="flex items-center gap-2 text-[14px] font-semibold text-bad">
                            <Icon icon={TriangleAlert} />
                            {exchange.modelDown ? 'Ollama is not responding.' : 'The answer was interrupted.'}
                        </p>
                        <p className="mt-1 text-[14px] leading-snug text-ink-2">{exchange.error}</p>
                        <button
                            type="button"
                            onClick={onRetry}
                            className="btn-lift mt-3 rounded-sm border border-ink px-3 py-1.5 font-mono text-[11px] font-semibold uppercase tracking-wider text-ink hover:bg-ink hover:text-paper"
                        >
                            Ask again
                        </button>
                    </div>
                )}

                {exchange.sources.length > 0 && !waiting && (
                    <ul className="mt-5 flex flex-wrap gap-1.5" aria-label="Sources for this answer">
                        {exchange.sources.map((source) => {
                            const used = cited.includes(source.n);

                            return (
                                <li key={source.chunk_id}>
                                    <button
                                        type="button"
                                        onClick={() => onCite(source.n)}
                                        onMouseEnter={() => onHover(source.n)}
                                        onMouseLeave={() => onHover(null)}
                                        className={`flex max-w-[15rem] items-baseline gap-1.5 rounded-sm border px-2 py-1 font-mono text-[11px] transition-colors hover:border-signal-fill hover:bg-signal-wash ${
                                            used ? 'border-signal/60 text-ink' : 'border-rule text-ink-3'
                                        }`}
                                        title={used ? 'Cited in the answer' : 'Retrieved, but not cited in the answer'}
                                    >
                                        <span className={used ? 'font-semibold text-signal' : ''}>{source.n}</span>
                                        <span className="truncate">{source.document_name}</span>
                                    </button>
                                </li>
                            );
                        })}
                    </ul>
                )}

                {finished && exchange.sources.length > 0 && cited.length === 0 && exchange.answer !== '' && (
                    <p className="mt-3 max-w-prose text-[13px] leading-snug text-ink-3">
                        The model did not mark which passages it used, so all {exchange.sources.length} it was given are
                        listed above.
                    </p>
                )}

                {finished && (
                    <footer className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 font-mono text-[11.5px] text-ink-3">
                        {exchange.totalTokens !== null && exchange.totalTokens > 0 && (
                            <span>{exchange.totalTokens} tokens</span>
                        )}
                        {elapsed && <span>{elapsed}</span>}
                        <span>{model}, local</span>

                        <span className="ml-auto flex items-center gap-4">
                            {exchange.sources.length > 0 && (
                                <button
                                    type="button"
                                    onClick={onShowSources}
                                    className="uppercase tracking-wider text-ink-2 hover:text-ink xl:hidden"
                                >
                                    Sources
                                </button>
                            )}
                            {exchange.answer !== '' && (
                                <button
                                    type="button"
                                    onClick={() => void copy()}
                                    className="uppercase tracking-wider text-ink-2 hover:text-ink"
                                >
                                    <span className="inline-flex items-center gap-1.5">
                                        <Icon icon={copied ? Check : Copy} />
                                        {copied ? 'Copied' : 'Copy'}
                                    </span>
                                </button>
                            )}
                        </span>
                    </footer>
                )}
            </div>
        </article>
    );
}
