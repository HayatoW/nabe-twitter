import { Link } from '@inertiajs/react';

export default function PostCard({ post, permalink }) {
    const date = <time dateTime={post.created_at}>{new Date(post.created_at).toLocaleString()}</time>;
    return (
        <article>
            <header><strong>Hayato</strong> · {permalink ? <Link href={'/posts/' + post.id}>{date}</Link> : date}</header>
            {post.body && <p className="post-text">{post.body}</p>}
            {post.images.map((url, index) => (
                <img key={url} src={url} alt={'添付画像 ' + (index + 1)} loading="lazy" />
            ))}
        </article>
    );
}
