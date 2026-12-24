import { useCallback, useEffect, useState } from 'react';
import { getStatus } from '@/lib/api';
import type { OllamaStatus } from '@/types';

const INTERVAL_MS = 10_000;

export interface StatusState {
    status: OllamaStatus | null;
    /** The server itself could not be reached, which is different from Ollama being down. */
    offline: boolean;
    refresh: () => void;
}

export function useStatus(): StatusState {
    const [status, setStatus] = useState<OllamaStatus | null>(null);
    const [offline, setOffline] = useState(false);

    const refresh = useCallback(() => {
        const controller = new AbortController();

        getStatus(controller.signal)
            .then((next) => {
                setStatus(next);
                setOffline(false);
            })
            .catch((error) => {
                if (error?.name !== 'AbortError') setOffline(true);
            });

        return () => controller.abort();
    }, []);

    useEffect(() => {
        const stop = refresh();
        const timer = window.setInterval(refresh, INTERVAL_MS);
        const onFocus = () => refresh();

        window.addEventListener('focus', onFocus);

        return () => {
            stop();
            window.clearInterval(timer);
            window.removeEventListener('focus', onFocus);
        };
    }, [refresh]);

    return { status, offline, refresh };
}
