/** Three linked points: a nearest-neighbour graph, which is what the index is. One is lit. */
export function Mark({ className = 'size-6' }: { className?: string }) {
    return (
        <svg viewBox="0 0 24 24" fill="none" aria-hidden className={className}>
            <path d="M5.5 17.5 12 6l6.5 9" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
            <path d="M5.5 17.5h13" stroke="currentColor" strokeWidth="1.4" opacity="0.5" />
            <circle cx="5.5" cy="17.5" r="2" fill="currentColor" />
            <circle cx="18.5" cy="15" r="2" fill="currentColor" />
            <circle cx="12" cy="6" r="2.4" fill="var(--signal-fill)" />
        </svg>
    );
}

export default function Logo() {
    return (
        <span className="inline-flex items-center gap-2.5 text-ink">
            <Mark />
            <span className="font-mono text-[17px] font-semibold tracking-tight">cortex</span>
        </span>
    );
}
