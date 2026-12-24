import { Fragment } from 'react';
import { parseAnswer, withoutDanglingMarker, type Inline } from '@/lib/answer';
import type { Source } from '@/types';

interface Props {
    text: string;
    sources: Source[];
    streaming: boolean;
    activeSource: number | null;
    onCite: (n: number) => void;
    onHover: (n: number | null) => void;
}

/** The answer, set like prose, with each `[n]` marker linked to the passage it came from. */
export default function Answer({ text, sources, streaming, activeSource, onCite, onHover }: Props) {
    const blocks = parseAnswer(streaming ? withoutDanglingMarker(text) : text);
    const known = new Map(sources.map((source) => [source.n, source]));

    const renderInline = (runs: Inline[]) =>
        runs.map((run, index) => {
            if (run.kind === 'bold') return <strong key={index}>{run.text}</strong>;

            if (run.kind === 'code') {
                return (
                    <code key={index} className="rounded-sm bg-sunk px-1 py-px font-mono text-[0.82em] text-ink">
                        {run.text}
                    </code>
                );
            }

            if (run.kind === 'text') return <Fragment key={index}>{run.text}</Fragment>;

            const source = known.get(run.n);

            // A number the model invented is shown plainly, never as a working link.
            if (!source) {
                return (
                    <span
                        key={index}
                        className="font-mono text-[0.72em] text-ink-3 line-through decoration-1"
                        title={`The model cited [${run.n}], but no such source was retrieved.`}
                    >
                        [{run.n}]
                    </span>
                );
            }

            const active = activeSource === run.n;

            return (
                <button
                    key={index}
                    type="button"
                    onClick={() => onCite(run.n)}
                    onMouseEnter={() => onHover(run.n)}
                    onMouseLeave={() => onHover(null)}
                    onFocus={() => onHover(run.n)}
                    onBlur={() => onHover(null)}
                    aria-label={`Source ${run.n}: ${source.document_name}`}
                    aria-pressed={active}
                    className={[
                        'mx-px inline-flex h-[1.35em] min-w-[1.35em] -translate-y-[0.22em] items-center justify-center',
                        'rounded-sm border px-[0.3em] align-baseline font-mono text-[0.68em] font-medium leading-none',
                        'transition-colors',
                        active
                            ? 'border-signal-fill bg-signal-fill text-on-signal'
                            : 'border-signal/60 bg-signal-wash text-signal hover:border-signal-fill hover:bg-signal-fill hover:text-on-signal',
                    ].join(' ')}
                >
                    {run.n}
                </button>
            );
        });

    return (
        <div className={`font-serif text-[1.1rem] leading-[1.7] text-ink ${streaming ? 'caret-host' : ''}`}>
            {blocks.map((block, index) => {
                const last = index === blocks.length - 1;
                const caret = streaming && last ? 'caret' : '';

                if (block.kind === 'list') {
                    return (
                        <ul key={index} className="my-3 list-none space-y-1.5 pl-0 first:mt-0 last:mb-0">
                            {block.items.map((item, at) => (
                                <li key={at} className="flex gap-3">
                                    <span aria-hidden className="mt-[0.72em] h-px w-3 shrink-0 bg-ink-3" />
                                    <span className={streaming && last && at === block.items.length - 1 ? 'caret' : ''}>
                                        {renderInline(item)}
                                    </span>
                                </li>
                            ))}
                        </ul>
                    );
                }

                return (
                    <p key={index} className={`my-3 first:mt-0 last:mb-0 ${caret}`}>
                        {renderInline(block.inline)}
                    </p>
                );
            })}
            {streaming && blocks.length === 0 && <p className="caret my-0" />}
        </div>
    );
}
