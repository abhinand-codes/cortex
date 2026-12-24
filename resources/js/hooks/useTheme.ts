import { useCallback, useEffect, useState } from 'react';

export type Theme = 'light' | 'dark';

const KEY = 'cortex-theme';

function current(): Theme {
    return typeof document !== 'undefined' && document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

/** The theme is set before first paint by a script in app.html; this only toggles and persists it. */
export function useTheme(): [Theme, () => void] {
    const [theme, setTheme] = useState<Theme>(current);

    useEffect(() => {
        document.documentElement.dataset.theme = theme;
    }, [theme]);

    const toggle = useCallback(() => {
        setTheme((previous) => {
            const next = previous === 'dark' ? 'light' : 'dark';

            try {
                localStorage.setItem(KEY, next);
            } catch {
                // Private mode: the choice just won't survive a reload.
            }

            return next;
        });
    }, []);

    return [theme, toggle];
}
