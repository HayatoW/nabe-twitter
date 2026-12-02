import { Link } from '@inertiajs/react';
import { ArrowLeft, House, Radio } from 'lucide-react';

export default function FeedLayout({ title, children }) {
    return (
        <div className="feed-layout">
            <aside className="rail">
                <Link className="rail-brand" href="/" aria-label="nabe-twitter ホーム"><Radio aria-hidden="true" /></Link>
                <nav aria-label="メインナビゲーション">
                    <Link className="rail-home" href="/"><House aria-hidden="true" /><span>ホーム</span></Link>
                </nav>
            </aside>
            <main className="feed">
                <header className="feed-header">
                    {title !== 'タイムライン' && <Link className="back-link" href="/" aria-label="タイムラインに戻る"><ArrowLeft aria-hidden="true" /></Link>}
                    <div><h1>{title}</h1>{title === 'タイムライン' && <p>nabe-twitter</p>}</div>
                </header>
                {children}
            </main>
        </div>
    );
}
