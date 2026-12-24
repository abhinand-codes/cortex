import { Head, Link } from '@inertiajs/react';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import Composer from '@/components/Composer';
import { problemWith } from '@/components/EngineBanner';
import ExchangeView from '@/components/ExchangeView';
import Sheet from '@/components/Sheet';
import SourcePanel from '@/components/SourcePanel';
import { useChat } from '@/hooks/useChat';
import { useEngine } from '@/hooks/statusContext';
import Shell from '@/layouts/Shell';
import { listDocuments } from '@/lib/api';
import { plural } from '@/lib/format';
import type { Doc } from '@/types';

const WIDE = '(min-width: 1280px)';

function Skeleton() {
    return (
        <div aria-busy="true" aria-label="Loading" className="mx-auto max-w-3xl space-y-4 px-4 py-14 sm:px-8">
            <div className="skeleton h-9 w-2/3 rounded-sm" />
            <div className="skeleton h-4 w-1/2 rounded-sm" />
            <div className="flex gap-2 pt-4">
                <div className="skeleton h-9 w-44 rounded-sm" />
                <div className="skeleton h-9 w-36 rounded-sm" />
            </div>
        </div>
    );
}

function NothingToAsk() {
    return (
        <div className="mx-auto max-w-3xl px-4 py-14 sm:px-8 sm:py-20">
            <p className="label">Ask</p>
            <h1 className="mt-2 font-serif text-[2.1rem] font-medium leading-tight tracking-tight text-ink sm:text-[2.7rem]">
                There is nothing to ask about yet.
            </h1>
            <p className="mt-4 max-w-prose text-[16px] leading-relaxed text-ink-2">
                Cortex answers from your own documents, and only from them. Add one and, once it has been indexed,
                questions get answers with the exact passages cited.
            </p>
            <Link
                href="/library"
                className="mt-7 inline-block border border-signal-fill bg-signal-fill px-5 py-2.5 font-mono text-[12px] font-semibold uppercase tracking-wider text-on-signal hover:brightness-95"
            >
                Add a document
            </Link>
        </div>
    );
}

function Greeting({ ready, docs, onAsk }: { ready: number; docs: Doc[] | null; onAsk: (question: string) => void }) {
    const names = (docs ?? []).filter((doc) => doc.status === 'ready').slice(0, 3);

    return (
        <div className="mx-auto max-w-3xl px-4 py-12 sm:px-8 sm:py-20">
            <p className="label">Ask</p>
            <h1 className="mt-2 font-serif text-[2.1rem] font-medium leading-[1.1] tracking-tight text-ink sm:text-[2.9rem]">
                Ask anything about
                <br className="hidden sm:block" /> your {plural(ready, 'document')}.
            </h1>
            <p className="mt-4 max-w-prose text-[16px] leading-relaxed text-ink-2">
                Answers come only from what you have added, with the passages they rest on listed beside them.
            </p>

            {names.length > 0 && (
                <div className="mt-8">
                    <p className="label mb-2.5">Try</p>
                    <ul className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                        {names
                            .flatMap((doc) => [
                                `What is ${doc.name} about?`,
                                `Summarise the key points of ${doc.name}.`,
                            ])
                            .slice(0, 4)
                            .map((question) => (
                                <li key={question}>
                                    <button
                                        type="button"
                                        onClick={() => onAsk(question)}
                                        className="w-full border border-edge px-3 py-2 text-left text-[14px] text-ink hover:border-signal-fill hover:bg-signal-wash sm:w-auto"
                                    >
                                        {question}
                                    </button>
                                </li>
                            ))}
                    </ul>
                </div>
            )}
        </div>
    );
}

function Chat({ chatModel }: { chatModel: string }) {
    const engine = useEngine();
    const { exchanges, busy, send, stop, reset, retry } = useChat();

    const [docs, setDocs] = useState<Doc[] | null>(null);
    const [focused, setFocused] = useState<string | null>(null);
    const [selected, setSelected] = useState<number | null>(null);
    const [hovered, setHovered] = useState<number | null>(null);
    const [sheet, setSheet] = useState(false);

    const scroller = useRef<HTMLDivElement>(null);
    const pinned = useRef(true);

    useEffect(() => {
        void listDocuments()
            .then(setDocs)
            .catch(() => setDocs([]));
    }, []);

    const problem = problemWith(engine);
    const ready = engine.status?.library.ready ?? null;
    const blocked = problem ? 'Ollama is not ready' : ready === 0 ? 'Add a document first' : null;

    const current = exchanges.find((exchange) => exchange.id === focused) ?? exchanges[exchanges.length - 1] ?? null;
    const lastId = exchanges[exchanges.length - 1]?.id;

    useEffect(() => {
        setFocused(null);
        setSelected(null);
    }, [lastId]);

    useLayoutEffect(() => {
        const element = scroller.current;

        if (element && pinned.current) element.scrollTop = element.scrollHeight;
    }, [exchanges]);

    const onScroll = () => {
        const element = scroller.current;

        if (element) pinned.current = element.scrollHeight - element.scrollTop - element.clientHeight < 96;
    };

    const ask = useCallback(
        (question: string) => {
            pinned.current = true;
            void send(question);
        },
        [send],
    );

    const cite = (exchangeId: string, n: number) => {
        setFocused(exchangeId);
        setSelected(n);

        if (!window.matchMedia(WIDE).matches) setSheet(true);
    };

    const panel = (
        <SourcePanel
            sources={current?.sources ?? []}
            question={current?.question ?? null}
            loading={current?.phase === 'retrieving'}
            selected={selected}
            hovered={hovered}
            onSelect={setSelected}
        />
    );

    return (
        <>
            <Head title="Ask" />

            <div className="flex min-h-0 flex-1">
                <section className="flex min-w-0 flex-1 flex-col">
                    {exchanges.length > 0 && (
                        <div className="flex shrink-0 items-center justify-between border-b border-rule bg-sheet px-4 py-2.5 sm:px-6">
                            <p className="label">
                                {plural(exchanges.length, 'question')} ·{' '}
                                {engine.status ? plural(engine.status.library.ready, 'document') : '…'}
                            </p>
                            <button
                                type="button"
                                onClick={() => {
                                    reset();
                                    setFocused(null);
                                    setSelected(null);
                                }}
                                className="font-mono text-[11px] font-semibold uppercase tracking-wider text-ink-2 hover:text-ink"
                            >
                                New chat
                            </button>
                        </div>
                    )}

                    <div
                        ref={scroller}
                        onScroll={onScroll}
                        className="dot-grid scroll-quiet min-h-0 flex-1 overflow-y-auto"
                    >
                        {exchanges.length === 0 ? (
                            ready === null ? (
                                <Skeleton />
                            ) : ready === 0 ? (
                                <NothingToAsk />
                            ) : (
                                <Greeting ready={ready} docs={docs} onAsk={ask} />
                            )
                        ) : (
                            <div className="mx-auto max-w-3xl px-4 pb-6 pt-2 sm:px-8">
                                {exchanges.map((exchange) => (
                                    <ExchangeView
                                        key={exchange.id}
                                        exchange={exchange}
                                        model={chatModel}
                                        isCurrent={exchange.id === current?.id}
                                        activeSource={selected ?? hovered}
                                        onCite={(n) => cite(exchange.id, n)}
                                        onHover={(n) => {
                                            setHovered(n);
                                            if (n !== null) setFocused(exchange.id);
                                        }}
                                        onShowSources={() => {
                                            setFocused(exchange.id);
                                            setSheet(true);
                                        }}
                                        onRetry={retry}
                                    />
                                ))}
                            </div>
                        )}
                    </div>

                    <Composer
                        busy={busy}
                        model={chatModel}
                        blocked={blocked}
                        offerLibrary={!problem && ready === 0}
                        onSend={ask}
                        onStop={stop}
                    />
                </section>

                <aside
                    className="hidden w-[25rem] shrink-0 border-l border-rule bg-sheet xl:block"
                    aria-label="Sources"
                >
                    {panel}
                </aside>
            </div>

            <Sheet open={sheet} title="Sources" onClose={() => setSheet(false)}>
                <div className="h-[70dvh] max-h-full">{panel}</div>
            </Sheet>
        </>
    );
}

Chat.layout = (page: React.ReactNode) => <Shell>{page}</Shell>;

export default Chat;
