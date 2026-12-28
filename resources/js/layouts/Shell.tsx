import { Library, MessageSquare } from 'lucide-react';
import Icon from '@/components/Icon';
import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import EngineBanner, { problemWith } from '@/components/EngineBanner';
import EnginePanel, { EngineDot } from '@/components/EnginePanel';
import Logo from '@/components/Logo';
import ThemeToggle from '@/components/ThemeToggle';
import { StatusContext } from '@/hooks/statusContext';
import { useStatus } from '@/hooks/useStatus';

const NAV = [
    { href: '/', label: 'Ask', hint: 'Chat with your documents', icon: MessageSquare },
    { href: '/library', label: 'Library', hint: 'Upload and manage documents', icon: Library },
];

function Tabs({ path, className = '', vertical = false }: { path: string; className?: string; vertical?: boolean }) {
    return (
        <nav aria-label="Main" className={className}>
            <ul className={vertical ? 'space-y-px' : 'grid grid-cols-2'}>
                {NAV.map((item) => {
                    const current = item.href === '/' ? path === '/' : path.startsWith(item.href);

                    return (
                        <li key={item.href}>
                            <Link
                                href={item.href}
                                aria-current={current ? 'page' : undefined}
                                title={item.hint}
                                className={[
                                    vertical
                                        ? 'flex items-center gap-2.5 border-l-2 px-3 py-1.5 text-[13px]'
                                        : 'flex h-12 items-center justify-center gap-2 border-t-2 text-[13px]',
                                    current
                                        ? 'border-signal-fill bg-sunk font-semibold text-ink'
                                        : 'border-transparent text-ink-2 hover:bg-sunk/60 hover:text-ink',
                                ].join(' ')}
                            >
                                <Icon icon={item.icon} />
                                {item.label}
                            </Link>
                        </li>
                    );
                })}
            </ul>
        </nav>
    );
}

export default function Shell({ children }: { children: ReactNode }) {
    const { url } = usePage();
    const path = url.split('?')[0];
    const engine = useStatus();
    const problem = problemWith(engine);

    return (
        <StatusContext.Provider value={engine}>
            <a
                href="#content"
                className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 focus:bg-signal-fill focus:px-3 focus:py-2 focus:text-on-signal"
            >
                Skip to content
            </a>

            <div className="lg:grid lg:h-dvh lg:grid-cols-[14rem_minmax(0,1fr)]">
                <aside className="hidden flex-col border-r border-rule bg-sheet lg:flex">
                    <div className="px-4 pb-4 pt-4">
                        <Link href="/" aria-label="Cortex, home">
                            <Logo />
                        </Link>
                        <p className="mt-1.5 text-[12px] leading-snug text-ink-3">
                            Ask your documents. Everything runs on this machine.
                        </p>
                    </div>

                    <Tabs path={path} vertical className="px-2" />

                    <div className="mt-auto space-y-3 px-4 pb-4 pt-6">
                        <div>
                            <h2 className="label mb-2">Engine</h2>
                            <EnginePanel status={engine.status} offline={engine.offline} />
                        </div>
                        <div className="flex items-center justify-between border-t border-rule pt-3">
                            <ThemeToggle />
                            <span className="label" title="No API keys, no usage fees">
                                $0
                            </span>
                        </div>
                    </div>
                </aside>

                <div className="flex h-dvh min-h-0 min-w-0 flex-col">
                    <header className="z-20 flex h-12 shrink-0 items-center justify-between border-b border-rule bg-sheet px-4 lg:hidden">
                        <Link href="/" aria-label="Cortex, home">
                            <Logo />
                        </Link>
                        <div className="flex items-center gap-5">
                            <EngineDot status={engine.status} offline={engine.offline} />
                            <ThemeToggle />
                        </div>
                    </header>

                    {problem && <EngineBanner problem={problem} />}

                    <main id="content" className="flex min-h-0 flex-1 flex-col">
                        {children}
                    </main>

                    <div className="z-20 shrink-0 border-t border-rule bg-sheet pb-[env(safe-area-inset-bottom)] lg:hidden">
                        <Tabs path={path} />
                    </div>
                </div>
            </div>
        </StatusContext.Provider>
    );
}
