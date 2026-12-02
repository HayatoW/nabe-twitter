import { Head, Link } from '@inertiajs/react';
import { ArrowLeft, Radio } from 'lucide-react';
import { OwnerAccess } from '../OwnerControls';
import type { LoginProps } from '../page-props';

export default function Login({ csrf, enrolled, owner }: LoginProps) {
    return (
        <main className="login-page">
            <Head title="ログイン · nabe-twitter" />
            <section className="login-panel">
                <div className="login-brand"><Radio aria-hidden="true" /> nabe-twitter</div>
                <h1>{enrolled ? '投稿者ログイン' : '投稿者の初回設定'}</h1>
                <p>{owner ? 'ログイン済みです。' : enrolled ? '登録済みのパスキーでログインします。' : 'セットアップトークンを入力して、投稿に使うパスキーを登録します。'}</p>
                {!owner && <OwnerAccess csrf={csrf} enrolled={enrolled} />}
                <Link className="login-back" href="/"><ArrowLeft aria-hidden="true" />タイムラインに戻る</Link>
            </section>
        </main>
    );
}
