import { CircleCheck, CircleX, Trash2 } from 'lucide-react';
import Icon from '@/components/Icon';
import { useState } from 'react';
import PipelineGauge from '@/components/PipelineGauge';
import { isFinished, type Upload } from '@/hooks/useLibrary';
import { ago, bytes, plural } from '@/lib/format';
import type { Doc } from '@/types';

const KIND_LABEL: Record<Doc['kind'], string> = { txt: 'TXT', md: 'MD', pdf: 'PDF' };

function Kind({ label, tone = 'normal' }: { label: string; tone?: 'normal' | 'bad' }) {
    return (
        <span
            className={`flex h-7 w-10 shrink-0 items-center justify-center rounded-sm border font-mono text-[10px] font-semibold tracking-wider ${
                tone === 'bad' ? 'border-bad/60 text-bad' : 'border-edge text-ink-2'
            }`}
            aria-hidden
        >
            {label}
        </span>
    );
}

export function DocumentRow({ doc, onRemove }: { doc: Doc; onRemove: (id: number) => void }) {
    const [confirming, setConfirming] = useState(false);
    const failed = doc.status === 'failed';
    const working = !isFinished(doc);

    return (
        <li className="animate-[rise_0.25s_ease-out] px-4 py-3">
            <div className="flex items-start gap-3">
                <Kind label={KIND_LABEL[doc.kind]} tone={failed ? 'bad' : 'normal'} />

                <div className="min-w-0 flex-1">
                    <h3 className="truncate font-mono text-[13.5px] font-medium leading-snug text-ink" title={doc.name}>
                        {doc.name}
                    </h3>
                    <p className="mt-0.5 flex flex-wrap gap-x-3 font-mono text-[11.5px] text-ink-3">
                        <span>{bytes(doc.size_bytes)}</span>
                        {doc.chunk_count > 0 && <span>{plural(doc.chunk_count, 'chunk')}</span>}
                        <span>{ago(doc.created_at)}</span>
                    </p>
                </div>

                <div className="flex shrink-0 items-center gap-3">
                    {doc.status === 'ready' && (
                        <span className="label inline-flex items-center gap-1.5 !text-ok" aria-label="Ready">
                            <Icon icon={CircleCheck} />
                            Ready
                        </span>
                    )}
                    {failed && (
                        <span className="label inline-flex items-center gap-1.5 !text-bad" aria-label="Failed">
                            <Icon icon={CircleX} />
                            Failed
                        </span>
                    )}

                    {confirming ? (
                        <span className="flex items-center gap-1.5">
                            <button
                                type="button"
                                onClick={() => onRemove(doc.id)}
                                className="rounded-sm border border-bad bg-bad px-2 py-1 font-mono text-[11px] font-semibold uppercase tracking-wider text-paper"
                            >
                                Remove
                            </button>
                            <button
                                type="button"
                                onClick={() => setConfirming(false)}
                                className="px-2 py-1 font-mono text-[11px] uppercase tracking-wider text-ink-2 hover:text-ink"
                            >
                                Keep
                            </button>
                        </span>
                    ) : (
                        <button
                            type="button"
                            onClick={() => setConfirming(true)}
                            className="inline-flex rounded-sm p-1.5 text-ink-3 hover:bg-bad-wash hover:text-bad"
                            aria-label={`Remove ${doc.name}`}
                        >
                            <Icon icon={Trash2} />
                        </button>
                    )}
                </div>
            </div>

            {working && (
                <div className="mt-3 pl-[3.25rem]">
                    <PipelineGauge doc={doc} />
                    {doc.status === 'queued' && (
                        <p className="mt-2 font-mono text-[12px] text-ink-3">
                            Waiting for the queue worker to pick it up…
                        </p>
                    )}
                </div>
            )}

            {failed && (
                <div
                    role="alert"
                    className="mt-3 rounded-sm border border-bad/50 bg-bad-wash px-3 py-2 sm:ml-[3.25rem]"
                >
                    <p className="text-[13.5px] leading-snug text-ink">{doc.error ?? 'Ingestion failed.'}</p>
                    <PipelineGauge doc={doc} />
                    <p className="mt-2 text-[12.5px] text-ink-2">
                        Chunks that were already embedded were kept. Remove this document and upload it again to retry.
                    </p>
                </div>
            )}
        </li>
    );
}

export function UploadRow({ upload, onDismiss }: { upload: Upload; onDismiss: (key: string) => void }) {
    const failed = upload.error !== null;

    return (
        <li className="animate-[rise_0.25s_ease-out] px-4 py-3">
            <div className="flex items-start gap-3">
                <Kind
                    label={(upload.name.split('.').pop() ?? '?').slice(0, 4).toUpperCase()}
                    tone={failed ? 'bad' : 'normal'}
                />

                <div className="min-w-0 flex-1">
                    <h3
                        className="truncate font-mono text-[13.5px] font-medium leading-snug text-ink"
                        title={upload.name}
                    >
                        {upload.name}
                    </h3>
                    <p className="mt-0.5 font-mono text-[12px] text-ink-3">{bytes(upload.size)}</p>
                </div>

                {failed && (
                    <button
                        type="button"
                        onClick={() => onDismiss(upload.key)}
                        className="px-1 py-1 font-mono text-[11px] uppercase tracking-wider text-ink-3 hover:text-ink"
                    >
                        Dismiss
                    </button>
                )}
            </div>

            {failed ? (
                <p
                    role="alert"
                    className="mt-3 rounded-sm border border-bad/50 bg-bad-wash px-3 py-2 text-[13px] text-ink sm:ml-[3.25rem]"
                >
                    {upload.error}
                </p>
            ) : (
                <div className="mt-3 pl-[3.25rem]">
                    <PipelineGauge uploading={upload.progress} />
                </div>
            )}
        </li>
    );
}

export function DocumentSkeleton() {
    return (
        <li className="flex items-start gap-3 px-4 py-3" aria-hidden>
            <div className="skeleton h-7 w-10 shrink-0 rounded-sm" />
            <div className="flex-1 space-y-2.5 pt-0.5">
                <div className="skeleton h-4 w-2/5 rounded-sm" />
                <div className="skeleton h-3 w-1/4 rounded-sm" />
            </div>
        </li>
    );
}
