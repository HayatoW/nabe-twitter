import { createInertiaApp } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';
import { withMonitoring } from './monitoring';
import Timeline from './pages/Timeline';
import Post from './pages/Post';
import Login from './pages/Login';
import './plain.css';

const pages = { Timeline, Post, Login };

createInertiaApp({
    resolve: (name) => pages[name],
    async setup({ el, App, props }) {
        const app = await withMonitoring(props.initialPage.props.sentryDsn, <App {...props} />);
        createRoot(el).render(app);
    },
});
