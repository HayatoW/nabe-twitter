import { createInertiaApp } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';
import Timeline from './pages/Timeline';
import Post from './pages/Post';
import './plain.css';

const pages = { Timeline, Post };

createInertiaApp({
    resolve: (name) => pages[name],
    setup({ el, App, props }) {
        createRoot(el).render(<App {...props} />);
    },
});
