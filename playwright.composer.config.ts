import { defineConfig } from '@playwright/test';

// 投稿フォームのUIと送信内容を、認証済みのInertiaページを使って検証する。
// 認証・DB・Storageとの結合テストは既存のtest:e2eで実行する。
export default defineConfig({
    testDir: 'tests',
    testMatch: 'composer.spec.ts',
    use: {
        baseURL: 'http://localhost:4173',
        browserName: 'chromium',
        colorScheme: 'dark',
        launchOptions: process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : {},
    },
    webServer: {
        command: 'npm run build && npm exec vite preview -- --host 0.0.0.0 --port 4173 --strictPort',
        url: 'http://localhost:4173/build/manifest.json',
        reuseExistingServer: !process.env.CI,
    },
});
