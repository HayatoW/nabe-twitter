import { Link } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import type { ReactNode } from 'react';

export default function FeedLayout({ title, children }: { title: string; children: ReactNode }) {
    return (
        <main className="feed">
            <header className="feed-header">
                {title !== 'タイムライン' && <Link className="back-link" href="/" aria-label="タイムラインに戻る"><ArrowLeft aria-hidden="true" /></Link>}
                <div><h1>{title}</h1>{title === 'タイムライン' && <p>nabe-twitter</p>}</div>
            </header>
            {children}
        </main>
    );
}
