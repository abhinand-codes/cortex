import { TriangleAlert } from 'lucide-react';
import Icon from '@/components/Icon';
import type { StatusState } from '@/hooks/useStatus';

interface Problem {
    title: string;
    detail: string;
    command?: string;
}

/** The most useful single thing to tell the user, or `null` when everything is fine. */
export function problemWith({ status, offline }: Pick<StatusState, 'status' | 'offline'>): Problem | null {
    if (offline) {
        return {
            title: 'Lost connection to Cortex.',
            detail: 'The server is not answering. This page reconnects by itself once it is back.',
        };
    }

    if (!status) return null;

    const { ollama } = status;

    if (!ollama.reachable) {
        return {
            title: 'Ollama is not running.',
            detail: 'Cortex needs it for embeddings and answers. Start the Ollama app, or run:',
            command: 'ollama serve',
        };
    }

    if (!ollama.chat_model.ready) {
        return {
            title: `The chat model ${ollama.chat_model.name} has not been pulled.`,
            detail: 'Questions cannot be answered until it is. Run:',
            command: `ollama pull ${ollama.chat_model.name}`,
        };
    }

    if (!ollama.embedding_model.ready) {
        return {
            title: `The embedding model ${ollama.embedding_model.name} has not been pulled.`,
            detail: 'Documents cannot be indexed, or questions searched, without it. Run:',
            command: `ollama pull ${ollama.embedding_model.name}`,
        };
    }

    return null;
}

export default function EngineBanner({ problem }: { problem: Problem }) {
    return (
        <div
            role="alert"
            className="flex flex-wrap items-baseline gap-x-3 gap-y-1 border-b border-bad/50 bg-bad-wash px-4 py-2 text-[13px] text-ink sm:px-6"
        >
            <strong className="inline-flex items-center gap-2 font-semibold text-bad">
                <Icon icon={TriangleAlert} />
                {problem.title}
            </strong>
            <span className="text-ink-2">{problem.detail}</span>
            {problem.command && (
                <code className="rounded-sm border border-bad/40 bg-sheet px-1.5 py-0.5 font-mono text-[12.5px] text-ink">
                    {problem.command}
                </code>
            )}
        </div>
    );
}
