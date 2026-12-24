import type { Doc, OllamaStatus } from '@/types';

export class ApiError extends Error {
    constructor(
        public status: number,
        message: string,
    ) {
        super(message);
    }
}

function messageFrom(body: any, fallback: string): string {
    const first = body?.errors ? (Object.values(body.errors)[0] as string[] | undefined)?.[0] : undefined;

    return first ?? body?.message ?? fallback;
}

async function failure(response: Response): Promise<ApiError> {
    let body: unknown = null;

    try {
        body = await response.json();
    } catch {
        // Not JSON; the generic message is all there is.
    }

    return new ApiError(response.status, messageFrom(body, `Request failed (${response.status})`));
}

async function json<T>(input: string, init?: RequestInit): Promise<T> {
    const headers = new Headers(init?.headers);

    headers.set('Accept', 'application/json');

    const response = await fetch(input, { ...init, headers });

    if (!response.ok) throw await failure(response);

    return response.status === 204 ? (undefined as T) : response.json();
}

export const listDocuments = (signal?: AbortSignal) => json<Doc[]>('/api/documents', { signal });

export const deleteDocument = (id: number) => json<void>(`/api/documents/${id}`, { method: 'DELETE' });

export const getStatus = (signal?: AbortSignal) => json<OllamaStatus>('/api/status', { signal });

export { failure, messageFrom };

/** XHR rather than fetch because fetch cannot report upload progress. */
export function uploadDocument(file: File, onProgress: (fraction: number) => void, signal?: AbortSignal): Promise<Doc> {
    return new Promise((resolve, reject) => {
        const request = new XMLHttpRequest();
        const form = new FormData();

        form.append('file', file);

        request.open('POST', '/api/documents');
        request.setRequestHeader('Accept', 'application/json');

        request.upload.onprogress = (event) => {
            if (event.lengthComputable) onProgress(event.loaded / event.total);
        };

        request.onload = () => {
            let body: unknown = null;

            try {
                body = JSON.parse(request.responseText);
            } catch {
                // Fall through to the status check.
            }

            if (request.status >= 200 && request.status < 300) return resolve(body as Doc);

            reject(new ApiError(request.status, messageFrom(body, `Upload failed (${request.status})`)));
        };

        request.onerror = () => reject(new ApiError(0, 'Could not reach Cortex. Is the server still running?'));
        request.onabort = () => reject(new DOMException('Upload cancelled', 'AbortError'));

        signal?.addEventListener('abort', () => request.abort());

        request.send(form);
    });
}
