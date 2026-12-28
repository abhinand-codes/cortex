import { useTheme } from '@/hooks/useTheme';

export default function ThemeToggle({ className = '' }: { className?: string }) {
    const [theme, toggle] = useTheme();
    const dark = theme === 'dark';

    return (
        <button
            type="button"
            onClick={toggle}
            role="switch"
            aria-checked={dark}
            aria-label="Dark mode"
            className={`group inline-flex items-center gap-2.5 rounded-sm text-ink-2 hover:text-ink ${className}`}
        >
            <span
                className="relative inline-flex h-[18px] w-8 items-center rounded-sm border border-edge bg-sunk"
                aria-hidden
            >
                <span
                    className={`absolute top-px size-3 rounded-[2px] bg-signal-fill transition-transform duration-200 ${
                        dark ? 'translate-x-[15px]' : 'translate-x-px'
                    }`}
                />
            </span>
            <span className="label group-hover:text-ink">{dark ? 'Dark' : 'Light'}</span>
        </button>
    );
}
