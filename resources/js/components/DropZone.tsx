import { useRef, useState, type DragEvent } from 'react';
import { ACCEPTED, MAX_BYTES } from '@/hooks/useLibrary';
import { bytes } from '@/lib/format';

export default function DropZone({
    onFiles,
    compact = false,
}: {
    onFiles: (files: File[]) => void;
    compact?: boolean;
}) {
    const input = useRef<HTMLInputElement>(null);
    const [depth, setDepth] = useState(0);
    const dragging = depth > 0;

    const hasFiles = (event: DragEvent) => Array.from(event.dataTransfer.types).includes('Files');

    const pick = (list: FileList | null) => {
        if (list && list.length > 0) onFiles(Array.from(list));
        if (input.current) input.current.value = '';
    };

    return (
        <label
            onDragEnter={(event) => {
                if (!hasFiles(event)) return;
                event.preventDefault();
                setDepth((value) => value + 1);
            }}
            onDragOver={(event) => hasFiles(event) && event.preventDefault()}
            onDragLeave={() => setDepth((value) => Math.max(0, value - 1))}
            onDrop={(event) => {
                event.preventDefault();
                setDepth(0);
                pick(event.dataTransfer.files);
            }}
            className={[
                'ticks group relative block cursor-pointer border border-transparent text-center transition-colors',
                'has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-signal',
                compact ? 'px-5 py-6' : 'px-5 py-10 sm:py-14',
                dragging ? 'bg-signal-wash' : 'bg-sunk/70 hover:bg-sunk',
            ].join(' ')}
        >
            <input
                ref={input}
                type="file"
                multiple
                accept={ACCEPTED.map((extension) => `.${extension}`).join(',')}
                onChange={(event) => pick(event.target.files)}
                className="sr-only"
            />

            <span className="label block !text-ink-2">{dragging ? 'Release to upload' : 'Add documents'}</span>

            <span className="mt-3 block font-serif text-[1.6rem] leading-tight text-ink sm:text-[1.9rem]">
                {dragging ? 'Drop them here' : 'Drag files here, or choose them'}
            </span>

            <span className="mx-auto mt-3 block max-w-md font-mono text-[12px] leading-relaxed text-ink-3">
                .txt · .md · .pdf · up to {bytes(MAX_BYTES)} each
            </span>

            <span className="mx-auto mt-1.5 block max-w-md text-[13px] text-ink-3">
                Files are read and indexed on this machine. Nothing is sent anywhere else.
            </span>

            <span className="mt-5 inline-block border border-ink bg-ink px-4 py-2 font-mono text-[12px] font-semibold uppercase tracking-wider text-paper group-hover:bg-signal-fill group-hover:text-on-signal sm:hidden">
                Choose files
            </span>
        </label>
    );
}
