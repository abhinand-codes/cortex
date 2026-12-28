import { useEffect, useRef } from 'react';
import { plural } from '@/lib/format';
import type { Source } from '@/types';

interface Props {
    sources: Source[];
    question: string | null;
    /** True while retrieval is still running and there is nothing to show yet. */
    loading: boolean;
    selected: number | null;
    hovered: number | null;
    onSelect: (n: number | null) => void;
}

function Card({ source, lit, open, onSelect }: { source: Source; lit: boolean; open: boolean; onSelect: () => void }) {
    const ref = useRef<HTMLElement>(null);

    useEffect(() => {
        if (open) ref.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }, [open]);

    return (
        <article
            ref={ref}
            id={`source-${source.n}`}
            className={`border-b border-l-2 border-b-rule px-4 py-3 transition-colors ${
                lit ? 'border-l-signal-fill bg-signal-wash' : 'border-l-transparent hover:bg-sunk'
            }`}
        >
            <button type="button" onClick={onSelect} className="block w-full text-left" aria-expanded={open}>
                <span className="flex items-baseline gap-2">
                    <span
                        className={`inline-flex h-[1.5em] min-w-[1.5em] items-center justify-center rounded-sm border px-1 font-mono text-[11px] font-semibold ${
                            lit ? 'border-signal-fill bg-signal-fill text-on-signal' : 'border-signal/60 text-signal'
                        }`}
                    >
                        {source.n}
                    </span>
                    <span className="min-w-0 flex-1 truncate font-mono text-[12.5px] font-medium text-ink">
                        {source.document_name}
                    </span>
                </span>

                <span className="mt-1 flex flex-wrap gap-x-3 font-mono text-[11px] text-ink-3">
                    <span>passage {source.position + 1}</span>
                    <span>
                        bytes {source.start_offset.toLocaleString('en-US')}–{source.end_offset.toLocaleString('en-US')}
                    </span>
                    <span title="Cosine similarity between the question and this passage">
                        match {source.score.toFixed(2)}
                    </span>
                </span>
            </button>

            <p
                className={`scroll-quiet mt-2.5 whitespace-pre-wrap text-[13.5px] leading-relaxed text-ink-2 ${
                    open ? 'max-h-[28rem] overflow-y-auto' : 'line-clamp-4'
                }`}
            >
                {source.content}
            </p>
        </article>
    );
}

export default function SourcePanel({ sources, question, loading, selected, hovered, onSelect }: Props) {
    return (
        <div className="flex h-full min-h-0 flex-col">
            <header className="shrink-0 border-b border-rule px-4 py-3">
                <h2 className="label">Sources</h2>
                {question && (
                    <p className="mt-1 line-clamp-2 text-[13.5px] leading-snug text-ink-2">
                        {sources.length > 0
                            ? `${plural(sources.length, 'passage')} for “${question}”`
                            : `For “${question}”`}
                    </p>
                )}
            </header>

            <div className="scroll-quiet min-h-0 flex-1 overflow-y-auto py-1">
                {loading && (
                    <div aria-busy="true" aria-label="Searching the index" className="space-y-5 px-4 py-4">
                        {[0, 1, 2].map((key) => (
                            <div key={key} className="space-y-2.5">
                                <div className="skeleton h-4 w-2/3 rounded-sm" />
                                <div className="skeleton h-3 w-full rounded-sm" />
                                <div className="skeleton h-3 w-5/6 rounded-sm" />
                            </div>
                        ))}
                    </div>
                )}

                {!loading && sources.length === 0 && (
                    <div className="px-4 py-8">
                        <p className="text-[14px] font-semibold text-ink">
                            {question ? 'No passage was close enough.' : 'Passages appear here.'}
                        </p>
                        <p className="mt-1.5 text-[14px] leading-relaxed text-ink-3">
                            {question
                                ? 'Nothing in your library matched well enough to answer from, so Cortex says so instead of guessing.'
                                : 'Ask a question and the passages the answer is built from are listed here. Select a [number] in an answer to jump to its passage.'}
                        </p>
                    </div>
                )}

                {sources.map((source) => (
                    <Card
                        key={source.chunk_id}
                        source={source}
                        lit={selected === source.n || hovered === source.n}
                        open={selected === source.n}
                        onSelect={() => onSelect(selected === source.n ? null : source.n)}
                    />
                ))}
            </div>
        </div>
    );
}
