import type { StatusState } from '@/hooks/useStatus';
import { plural } from '@/lib/format';

function Row({ label, value, tone }: { label: string; value: string; tone?: 'ok' | 'bad' | 'dim' }) {
    const color = tone === 'ok' ? 'text-ok' : tone === 'bad' ? 'text-bad' : 'text-ink-2';

    return (
        <div className="flex items-baseline justify-between gap-3 py-[3px]">
            <dt className="label shrink-0">{label}</dt>
            <dd className={`truncate text-right font-mono text-[12px] ${color}`}>{value}</dd>
        </div>
    );
}

/** The engine's instrument panel: what is running, and how much it has indexed. */
export default function EnginePanel({ status, offline }: Pick<StatusState, 'status' | 'offline'>) {
    if (!status) {
        return (
            <div aria-busy="true" aria-label="Checking the engine" className="space-y-2.5 py-1">
                {[70, 55, 62, 48].map((width) => (
                    <div key={width} className="skeleton h-3 rounded-sm" style={{ width: `${width}%` }} />
                ))}
            </div>
        );
    }

    const { ollama, library } = status;
    const chat = ollama.chat_model;
    const embed = ollama.embedding_model;

    return (
        <dl>
            <Row
                label="Ollama"
                value={offline ? 'unknown' : ollama.reachable ? 'online' : 'offline'}
                tone={offline ? 'dim' : ollama.reachable ? 'ok' : 'bad'}
            />
            <Row
                label="Chat"
                value={chat.ready ? chat.name : `${chat.name}: missing`}
                tone={chat.ready ? 'ok' : 'bad'}
            />
            <Row
                label="Embed"
                value={embed.ready ? embed.name : `${embed.name}: missing`}
                tone={embed.ready ? 'ok' : 'bad'}
            />
            <div className="my-2 border-t border-rule" />
            <Row label="Indexed" value={plural(library.chunks, 'chunk')} />
            <Row label="From" value={plural(library.ready, 'document')} />
        </dl>
    );
}

/** The one-line version, for the mobile top bar. */
export function EngineDot({ status, offline }: Pick<StatusState, 'status' | 'offline'>) {
    const healthy =
        !offline && status?.ollama.reachable && status.ollama.chat_model.ready && status.ollama.embedding_model.ready;
    const unknown = !status && !offline;

    const label = unknown ? 'Checking engine' : healthy ? 'Engine ready' : 'Engine needs attention';

    return (
        <span className="inline-flex items-center gap-2" role="status" aria-label={label}>
            <span aria-hidden className={`size-2 ${unknown ? 'skeleton' : healthy ? 'bg-ok' : 'bg-bad'}`} />
            <span className="label">{unknown ? '…' : healthy ? 'local' : 'check'}</span>
        </span>
    );
}
