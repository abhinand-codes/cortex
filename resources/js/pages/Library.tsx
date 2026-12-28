import { Head } from '@inertiajs/react';
import DropZone from '@/components/DropZone';
import { DocumentRow, DocumentSkeleton, UploadRow } from '@/components/DocumentRow';
import { useLibrary } from '@/hooks/useLibrary';
import Shell from '@/layouts/Shell';
import { plural } from '@/lib/format';

function EmptyLibrary() {
    return (
        <div className="panel px-5 py-8 sm:py-10">
            <svg
                viewBox="0 0 220 60"
                className="mb-4 h-10 w-36 text-edge"
                aria-hidden
                fill="none"
                stroke="currentColor"
            >
                <path d="M2 54h216" strokeWidth="1.4" />
                <path d="M14 54V20m22 34V8m22 46V28m30 26V14" strokeWidth="1.4" strokeDasharray="3 4" />
                <path d="M120 54V30h24v24m10 0V16h26v38" strokeWidth="1.4" strokeDasharray="3 4" />
            </svg>
            <h3 className="text-[16px] font-semibold text-ink">Nothing indexed yet.</h3>
            <p className="mt-2 max-w-prose text-[13.5px] leading-relaxed text-ink-2">
                Add a document and Cortex splits it into passages, embeds each one with a local model, and builds a
                search index you can ask questions against. A saved Wikipedia article, a Markdown note or a PDF paper is
                a good first try.
            </p>
        </div>
    );
}

function Library() {
    const { docs, loadError, uploads, upload, dismiss, remove, reload } = useLibrary();

    const count = docs?.length ?? 0;
    const empty = docs !== null && count === 0 && uploads.length === 0;

    return (
        <>
            <Head title="Library" />

            <div className="scroll-quiet min-h-0 flex-1 overflow-y-auto">
                <div className="mx-auto w-full max-w-3xl px-4 pb-12 pt-6 sm:px-8 sm:pt-8">
                    <header className="mb-5">
                        <p className="label">Library</p>
                        <h1 className="mt-1.5 text-[1.5rem] font-semibold leading-none tracking-tight text-ink sm:text-[1.9rem]">
                            Your documents
                        </h1>
                        <p className="mt-2 text-[13.5px] text-ink-2">
                            {docs === null
                                ? 'Loading your library…'
                                : count === 0
                                  ? 'Add something to ask questions about.'
                                  : `${plural(count, 'document')} on this machine.`}
                        </p>
                    </header>

                    <DropZone onFiles={upload} compact={!empty && count > 0} />

                    <section className="mt-7" aria-labelledby="documents-heading">
                        <h2 id="documents-heading" className="label mb-2">
                            Documents
                        </h2>

                        {loadError && (
                            <div
                                role="alert"
                                className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-sm border border-bad/50 bg-bad-wash px-3 py-3"
                            >
                                <p className="text-[14px] text-ink">
                                    <strong className="text-bad">Could not load your library.</strong> {loadError}
                                </p>
                                <button
                                    type="button"
                                    onClick={() => void reload()}
                                    className="rounded-sm border border-ink px-3 py-1.5 font-mono text-[11px] font-semibold uppercase tracking-wider text-ink hover:bg-ink hover:text-paper"
                                >
                                    Try again
                                </button>
                            </div>
                        )}

                        {docs === null && !loadError && (
                            <ul aria-busy="true" aria-label="Loading documents" className="panel divide-y divide-rule">
                                {[0, 1, 2].map((key) => (
                                    <DocumentSkeleton key={key} />
                                ))}
                            </ul>
                        )}

                        {(uploads.length > 0 || (docs !== null && count > 0)) && (
                            <ul className="panel divide-y divide-rule">
                                {uploads.map((item) => (
                                    <UploadRow key={item.key} upload={item} onDismiss={dismiss} />
                                ))}
                                {docs?.map((doc) => (
                                    <DocumentRow key={doc.id} doc={doc} onRemove={(id) => void remove(id)} />
                                ))}
                            </ul>
                        )}

                        {empty && !loadError && <EmptyLibrary />}
                    </section>
                </div>
            </div>
        </>
    );
}

Library.layout = (page: React.ReactNode) => <Shell>{page}</Shell>;

export default Library;
