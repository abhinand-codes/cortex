export type DocStatus = 'queued' | 'extracting' | 'chunking' | 'embedding' | 'indexing' | 'ready' | 'failed';

export interface Doc {
    id: number;
    name: string;
    kind: 'txt' | 'md' | 'pdf';
    size_bytes: number;
    status: DocStatus;
    error: string | null;
    chunk_count: number;
    embedded_count: number;
    created_at: string;
    updated_at: string;
}

export interface Source {
    n: number;
    chunk_id: number;
    document_id: number;
    document_name: string;
    position: number;
    start_offset: number;
    end_offset: number;
    score: number;
    content: string;
}

export interface ModelState {
    name: string;
    ready: boolean;
}

export interface OllamaStatus {
    ollama: {
        reachable: boolean;
        chat_model: ModelState;
        embedding_model: ModelState;
    };
    library: {
        documents: number;
        ready: number;
        chunks: number;
    };
}

export interface Turn {
    role: 'user' | 'assistant';
    content: string;
}
