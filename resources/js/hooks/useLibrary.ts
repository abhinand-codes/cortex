import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError, deleteDocument, listDocuments, uploadDocument } from '@/lib/api';
import { bytes } from '@/lib/format';
import type { Doc } from '@/types';

export const ACCEPTED = ['txt', 'md', 'markdown', 'pdf'];
export const MAX_BYTES = 50 * 1024 * 1024;
const POLL_MS = 1000;

export interface Upload {
    key: string;
    name: string;
    size: number;
    progress: number;
    error: string | null;
}

export function isFinished(doc: Doc): boolean {
    return doc.status === 'ready' || doc.status === 'failed';
}

function rejection(file: File): string | null {
    const extension = file.name.split('.').pop()?.toLowerCase() ?? '';

    if (!ACCEPTED.includes(extension)) return 'Only .txt, .md and .pdf files can be uploaded.';
    if (file.size === 0) return 'This file is empty.';
    if (file.size > MAX_BYTES) return `Too large (${bytes(file.size)}). The limit is ${bytes(MAX_BYTES)}.`;

    return null;
}

export function useLibrary() {
    /** `null` until the first response, so the page can show skeletons instead of a blank. */
    const [docs, setDocs] = useState<Doc[] | null>(null);
    const [loadError, setLoadError] = useState<string | null>(null);
    const [uploads, setUploads] = useState<Upload[]>([]);
    const counter = useRef(0);

    const load = useCallback(async () => {
        try {
            setDocs(await listDocuments());
            setLoadError(null);
        } catch (error) {
            setLoadError(error instanceof ApiError ? error.message : 'Could not reach Cortex.');
        }
    }, []);

    useEffect(() => {
        void load();
    }, [load]);

    const ingesting = docs?.some((doc) => !isFinished(doc)) ?? false;

    useEffect(() => {
        if (!ingesting) return;

        const timer = window.setInterval(() => void load(), POLL_MS);

        return () => window.clearInterval(timer);
    }, [ingesting, load]);

    const patchUpload = useCallback((key: string, patch: Partial<Upload>) => {
        setUploads((current) => current.map((upload) => (upload.key === key ? { ...upload, ...patch } : upload)));
    }, []);

    const upload = useCallback(
        (files: File[]) => {
            for (const file of files) {
                const key = `upload-${(counter.current += 1)}`;
                const problem = rejection(file);

                setUploads((current) => [
                    { key, name: file.name, size: file.size, progress: 0, error: problem },
                    ...current,
                ]);

                if (problem) continue;

                uploadDocument(file, (fraction) => patchUpload(key, { progress: fraction }))
                    .then((doc) => {
                        setUploads((current) => current.filter((item) => item.key !== key));
                        setDocs((current) => [doc, ...(current ?? [])]);
                    })
                    .catch((error: Error) => patchUpload(key, { error: error.message }));
            }
        },
        [patchUpload],
    );

    const dismiss = useCallback((key: string) => {
        setUploads((current) => current.filter((item) => item.key !== key));
    }, []);

    const remove = useCallback(
        async (id: number) => {
            const before = docs;

            setDocs((current) => current?.filter((doc) => doc.id !== id) ?? null);

            try {
                await deleteDocument(id);
            } catch {
                setDocs(before);
            }
        },
        [docs],
    );

    return { docs, loadError, uploads, ingesting, upload, dismiss, remove, reload: load };
}
