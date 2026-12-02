import { URL } from 'node:url';
import { defineConfig } from '@playwright/test';

const baseURL = process.env.E2E_BASE_URL ?? 'http://localhost:8000';
const url = new URL(baseURL);
if (url.protocol !== 'http:' || url.hostname !== 'localhost') {
    throw new Error('Passkey enrollment tests must run against a fresh local app on localhost.');
}

export default defineConfig({
    testDir: 'tests',
    testIgnore: 'composer.spec.ts',
    timeout: 60_000,
    use: {
        baseURL,
        browserName: 'chromium',
        colorScheme: 'dark',
        launchOptions: process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : {},
    },
});
