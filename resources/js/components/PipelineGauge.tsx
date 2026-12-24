import type { Doc } from '@/types';

export const STAGES = ['Upload', 'Extract', 'Chunk', 'Embed', 'Index', 'Ready'] as const;

const ACTIVE_STAGE: Record<Doc['status'], number> = {
    queued: 1,
    extracting: 1,
    chunking: 2,
    embedding: 3,
    indexing: 4,
    ready: 6,
    failed: -1,
};

/** Which stage a failed document died in, inferred from how far its progress got. */
export function failedStage(doc: Pick<Doc, 'chunk_count' | 'embedded_count'>): number {
    if (doc.chunk_count === 0) return 1;

    return doc.embedded_count < doc.chunk_count ? 3 : 4;
}

interface Props {
    /** A file still going up to the server. Takes the first stage. */
    uploading?: number;
    doc?: Pick<Doc, 'status' | 'chunk_count' | 'embedded_count' | 'error'>;
}

/**
 * The ingestion pipeline as a ruler with one tick per stage. Every number on it is read from
 * the server: upload progress from the browser, then the document's own status and counters.
 */
export default function PipelineGauge({ uploading, doc }: Props) {
    const failed = doc?.status === 'failed';
    const active = uploading !== undefined ? 0 : doc ? ACTIVE_STAGE[doc.status] : 0;
    const failedAt = failed && doc ? failedStage(doc) : -1;
    const queued = doc?.status === 'queued';

    return (
        <ol className="grid grid-cols-6 gap-1 sm:gap-1.5" aria-label="Ingestion progress">
            {STAGES.map((stage, index) => {
                const done = !failed && index < active;
                const current = !failed && index === active;
                const broken = failed && index === failedAt;
                const skipped = failed && index > failedAt;

                let fraction = 0;
                let caption = '';

                if (index === 0 && uploading !== undefined) {
                    fraction = uploading;
                    caption = `${Math.round(uploading * 100)}%`;
                } else if (index === 3 && doc && doc.chunk_count > 0 && (current || broken || done)) {
                    fraction = doc.embedded_count / doc.chunk_count;
                    caption = `${doc.embedded_count}/${doc.chunk_count}`;
                }

                const filled = done || (failed && index < failedAt);
                const showFraction = (current || broken) && caption !== '';

                return (
                    <li key={stage} aria-current={current ? 'step' : undefined} className="min-w-0">
                        <div
                            className={`label mb-1.5 flex items-baseline justify-between gap-1 !text-[10px] sm:!text-[11px] ${
                                broken ? '!text-bad' : current || done ? '!text-ink' : skipped ? 'opacity-50' : ''
                            }`}
                        >
                            <span className="truncate">{stage}</span>
                        </div>

                        <div
                            className={`relative h-1.5 overflow-hidden ${filled ? '' : 'bg-rule'} ${
                                broken ? 'bg-bad' : ''
                            }`}
                            role="progressbar"
                            aria-label={stage}
                            aria-valuemin={0}
                            aria-valuemax={100}
                            aria-valuenow={filled ? 100 : Math.round(fraction * 100)}
                        >
                            {filled && <div className="gauge-fill absolute inset-0" />}

                            {current && showFraction && (
                                <div
                                    className="gauge-fill absolute inset-y-0 left-0 transition-[width] duration-500"
                                    style={{ width: `${fraction * 100}%` }}
                                />
                            )}

                            {current && !showFraction && !queued && <div className="gauge-working absolute inset-0" />}
                        </div>

                        <div className="mt-1 h-4 font-mono text-[11px] text-ink-2" aria-hidden>
                            {caption}
                        </div>
                    </li>
                );
            })}
        </ol>
    );
}
