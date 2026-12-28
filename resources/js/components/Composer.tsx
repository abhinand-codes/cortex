import { ArrowUp, Square } from 'lucide-react';
import Icon from '@/components/Icon';
import { Link } from '@inertiajs/react';
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

interface Props {
    busy: boolean;
    model: string;
    /** Why asking is not possible right now, or `null` if it is. */
    blocked: string | null;
    /** Whether to offer a link to the library, which only helps when the library is what is missing. */
    offerLibrary?: boolean;
    onSend: (question: string) => void;
    onStop: () => void;
}

export default function Composer({ busy, model, blocked, offerLibrary = false, onSend, onStop }: Props) {
    const [value, setValue] = useState('');
    const field = useRef<HTMLTextAreaElement>(null);

    useEffect(() => {
        const element = field.current;

        if (!element) return;

        element.style.height = 'auto';
        element.style.height = `${Math.min(element.scrollHeight, 184)}px`;
    }, [value]);

    const canSend = value.trim() !== '' && !busy && blocked === null;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();

        if (!canSend) return;

        onSend(value);
        setValue('');
    };

    const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            submit();
        }
    };

    return (
        <form onSubmit={submit} className="shrink-0 border-t border-rule bg-sheet px-3 pb-2.5 pt-2.5 sm:px-6">
            <div className="mx-auto max-w-3xl">
                <div className="flex items-end gap-2 rounded-sm border border-edge bg-sunk focus-within:border-signal">
                    <label htmlFor="question" className="sr-only">
                        Your question
                    </label>
                    <textarea
                        id="question"
                        ref={field}
                        rows={1}
                        value={value}
                        onChange={(event) => setValue(event.target.value)}
                        onKeyDown={onKeyDown}
                        maxLength={2000}
                        placeholder={blocked ?? 'Ask about your documents…'}
                        className="max-h-[11.5rem] min-h-[2.75rem] flex-1 resize-none bg-transparent px-3 py-2.5 text-[15px] leading-snug text-ink outline-none placeholder:text-ink-3"
                    />

                    {busy ? (
                        <button
                            type="button"
                            onClick={onStop}
                            className="btn-lift m-1 shrink-0 rounded-sm border border-ink px-3 py-1.5 font-mono text-[12px] font-semibold uppercase tracking-wider text-ink hover:bg-ink hover:text-paper"
                        >
                            <span className="inline-flex items-center gap-1.5">
                                Stop
                                <Icon icon={Square} />
                            </span>
                        </button>
                    ) : (
                        <button
                            type="submit"
                            disabled={!canSend}
                            className="btn-lift m-1 shrink-0 rounded-sm border border-signal-fill bg-signal-fill px-3 py-1.5 font-mono text-[12px] font-semibold uppercase tracking-wider text-on-signal disabled:border-rule disabled:bg-sunk disabled:text-ink-3"
                        >
                            <span className="inline-flex items-center gap-1.5">
                                Ask
                                <Icon icon={ArrowUp} />
                            </span>
                        </button>
                    )}
                </div>

                <p className="mt-1.5 flex flex-wrap justify-between gap-x-4 font-mono text-[11px] text-ink-3">
                    <span>
                        {model} · runs on this machine
                        {blocked && offerLibrary && (
                            <>
                                {' '}
                                ·{' '}
                                <Link href="/library" className="text-signal underline underline-offset-2">
                                    Open library
                                </Link>
                            </>
                        )}
                    </span>
                    <span className="hidden sm:inline">Enter to ask · Shift+Enter for a new line</span>
                </p>
            </div>
        </form>
    );
}
