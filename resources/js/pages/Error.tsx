import { Head, Link } from '@inertiajs/react';
import { Mark } from '@/components/Logo';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const TITLES: Record<number, string> = {
    404: 'That page is not in the index.',
    419: 'This page has expired.',
    429: 'Slow down a moment.',
    500: 'Something broke on our side.',
    503: 'Cortex is not available right now.',
};

export default function Error({ error }: Props) {
    return (
        <>
            <Head title={`${error.status}`} />

            <div className="dot-grid flex min-h-dvh items-center bg-paper px-6 py-16 text-ink">
                <main className="mx-auto w-full max-w-xl">
                    <Mark className="size-8 text-ink" />
                    <p className="label mt-8">Error {error.status}</p>
                    <h1 className="mt-2 font-serif text-4xl font-medium leading-tight tracking-tight">
                        {TITLES[error.status] ?? 'Something went wrong.'}
                    </h1>
                    <p className="mt-4 text-[16px] leading-relaxed text-ink-2">{error.message}</p>
                    <Link
                        href="/"
                        className="mt-8 inline-block border border-ink px-4 py-2 font-mono text-[12px] font-semibold uppercase tracking-wider hover:bg-ink hover:text-paper"
                    >
                        Back to Ask
                    </Link>
                </main>
            </div>
        </>
    );
}
