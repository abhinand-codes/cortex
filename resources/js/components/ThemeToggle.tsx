import { Moon, Sun } from 'lucide-react';
import { ICON_SIZE, ICON_STROKE } from '@/components/Icon';
import { useTheme } from '@/hooks/useTheme';

/** Sun and moon sit on top of each other and swap with a short rotate-and-fade. */
export default function ThemeToggle({ className = '' }: { className?: string }) {
    const [theme, toggle] = useTheme();
    const dark = theme === 'dark';

    const glyph = 'absolute inset-0 transition-all duration-300 ease-out';

    return (
        <button
            type="button"
            onClick={toggle}
            aria-label={dark ? 'Switch to light theme' : 'Switch to dark theme'}
            className={`group inline-flex items-center gap-2 rounded-sm border border-transparent px-1.5 py-1 text-ink-2 transition-colors duration-200 hover:border-rule hover:text-ink ${className}`}
        >
            <span className="relative block size-[18px]" aria-hidden>
                <Sun
                    size={ICON_SIZE}
                    strokeWidth={ICON_STROKE}
                    className={`${glyph} ${dark ? 'rotate-90 scale-50 opacity-0' : 'rotate-0 scale-100 opacity-100'}`}
                />
                <Moon
                    size={ICON_SIZE}
                    strokeWidth={ICON_STROKE}
                    className={`${glyph} ${dark ? 'rotate-0 scale-100 opacity-100' : '-rotate-90 scale-50 opacity-0'}`}
                />
            </span>
            <span className="label transition-colors duration-200 group-hover:text-ink">{dark ? 'Dark' : 'Light'}</span>
        </button>
    );
}
