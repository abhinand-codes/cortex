import { X } from 'lucide-react';
import Icon from '@/components/Icon';
import { useEffect, useRef, type ReactNode } from 'react';

interface Props {
    open: boolean;
    title: string;
    onClose: () => void;
    children: ReactNode;
}

/** A bottom sheet for narrow screens, where the source panel has no room beside the answer. */
export default function Sheet({ open, title, onClose, children }: Props) {
    const close = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        if (!open) return;

        const previous = document.activeElement as HTMLElement | null;
        const overflow = document.body.style.overflow;

        document.body.style.overflow = 'hidden';
        close.current?.focus();

        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') onClose();
        };

        window.addEventListener('keydown', onKey);

        return () => {
            document.body.style.overflow = overflow;
            window.removeEventListener('keydown', onKey);
            previous?.focus?.();
        };
    }, [open, onClose]);

    if (!open) return null;

    return (
        <div className="fixed inset-0 z-40" role="dialog" aria-modal="true" aria-label={title}>
            <button
                type="button"
                tabIndex={-1}
                aria-label="Close sources"
                onClick={onClose}
                className="absolute inset-0 animate-[fade_0.2s_ease-out] bg-[var(--scrim)]"
            />

            <div className="absolute inset-x-0 bottom-0 flex max-h-[82dvh] animate-[sheet-up_0.28s_cubic-bezier(0.2,0.8,0.2,1)] flex-col border-t-2 border-signal-fill bg-sheet pb-[env(safe-area-inset-bottom)]">
                <div className="flex shrink-0 items-center justify-between border-b border-rule px-4 py-2">
                    <span className="h-1 w-10 bg-edge" aria-hidden />
                    <button
                        ref={close}
                        type="button"
                        onClick={onClose}
                        className="inline-flex rounded-sm p-1.5 text-ink-2 hover:text-ink"
                    >
                        <Icon icon={X} />
                        <span className="sr-only">Close</span>
                    </button>
                </div>

                <div className="min-h-0 flex-1">{children}</div>
            </div>
        </div>
    );
}
