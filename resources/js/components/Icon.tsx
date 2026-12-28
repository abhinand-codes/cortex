import type { LucideIcon } from 'lucide-react';

/** Every icon in the app goes through here, so size and stroke are set in exactly one place. */
export const ICON_SIZE = 18;
export const ICON_STROKE = 1.5;

export default function Icon({ icon: Glyph, className = '' }: { icon: LucideIcon; className?: string }) {
    return <Glyph size={ICON_SIZE} strokeWidth={ICON_STROKE} aria-hidden className={`shrink-0 ${className}`} />;
}
