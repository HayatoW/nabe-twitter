import { createInertiaApp } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';
import { withMonitoring } from './monitoring';
import Timeline from './pages/Timeline';
import Post from './pages/Post';
import Login from './pages/Login';
import Reply from './pages/Reply';
import type { SharedProps } from './page-props';
import './plain.css';

const pages = { Timeline, Post, Login, Reply };

createInertiaApp<SharedProps>({
    resolve(name) {
        if (!Object.hasOwn(pages, name)) throw new Error(`Unknown Inertia page: ${name}`);
        return pages[name as keyof typeof pages];
    },
    async setup({ el, App, props }) {
        const app = await withMonitoring(props.initialPage.props.sentryDsn, <App {...props} />);
        createRoot(el).render(app);
    },
});
