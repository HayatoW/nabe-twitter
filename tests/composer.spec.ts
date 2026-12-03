import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';

const timelinePost = {
    id: '0ac42ffd-9504-4bbd-9e4e-acdbdbc64b32', body: 'アバターを変えました。', images: [], created_at: '2026-12-03T10:00:00.000000Z',
    activity: { likes: 0, replies: 0, liked: false, liked_by_owner: false },
};

async function openComposer(page: Page, owner = true) {
    const manifest = JSON.parse(await readFile('public/build/manifest.json', 'utf8')) as Record<string, { file: string; css: string[] }>;
    const entry = manifest['resources/js/app.tsx'];
    const inertiaPage = {
        component: 'Timeline', url: '/', version: 'composer-test',
        props: {
            csrf: 'composer-test-csrf', sentryDsn: null, posts: [] as (typeof timelinePost)[], older: null, owner,
            ownerIdentity: { name: 'なべ', handle: '@nabe', avatar: null as string | null },
            // src/posts.rs の POST_LIMITS と同じ値
            limits: { maxBodyChars: 2000, maxImages: 4, maxUploadBytes: 3_670_016 },
        },
    };
    await page.route(/^http:\/\/localhost:4173\/$/, async (route) => {
        if (route.request().headers()['x-inertia']) {
            await route.fulfill({ json: inertiaPage, headers: { 'X-Inertia': 'true' } });
        } else {
            const data = JSON.stringify(inertiaPage).replaceAll('<', '\\u003c');
            await route.fulfill({ contentType: 'text/html; charset=utf-8', body: `<!doctype html><html lang="ja"><head>
                <meta name="viewport" content="width=device-width, initial-scale=1">
                ${entry.css.map((css) => `<link rel="stylesheet" href="/build/${css}">`).join('')}
                </head><body><div id="app"></div><script type="application/json" data-page="app">${data}</script>
                <script type="module" src="/build/${entry.file}"></script></body></html>` });
        }
    });
    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'タイムライン' })).toBeVisible();
    return inertiaPage;
}

async function image(page: Page, name = 'image.png', background = '#164e63') {
    const data = await page.evaluate((background) => {
        const canvas = document.createElement('canvas');
        canvas.width = 800;
        canvas.height = 600;
        const context = canvas.getContext('2d')!;
        context.fillStyle = background;
        context.fillRect(0, 0, 800, 600);
        context.fillStyle = '#ffffff';
        context.font = 'bold 68px sans-serif';
        context.fillText('週末のひとこま', 100, 290);
        context.font = '32px sans-serif';
        context.fillText('なべの日常', 100, 355);
        return canvas.toDataURL().split(',')[1];
    }, background);
    return { name, mimeType: 'image/png', buffer: Buffer.from(data, 'base64') };
}

test('空投稿を防ぎ、サーバーと同じUnicode文字数で上限を表示する', async ({ page }) => {
    await openComposer(page);
    const submit = page.getByRole('button', { name: 'ポストする' });
    const body = page.getByRole('textbox', { name: '投稿本文' });
    await expect(submit).toBeDisabled();
    await body.fill(' \n ');
    await expect(submit).toBeDisabled();
    await body.fill('🍲'.repeat(2000));
    await expect(submit).toBeEnabled();
    await expect(page.getByRole('status')).toHaveAttribute('aria-label', '残り0文字');
    await body.fill('🍲'.repeat(2001));
    await expect(submit).toBeDisabled();
    await expect(body).toHaveAttribute('aria-invalid', 'true');
    await body.fill('今日は鍋にしよう。\n野菜もたっぷり。');
    await expect(submit).toBeEnabled();
    await expect(body).toHaveAttribute('aria-invalid', 'false');
});

test('画像を追加・削除でき、残した画像だけを送信し、失敗後も入力を保つ', async ({ page }) => {
    await openComposer(page);
    const picker = page.getByLabel('画像を添付', { exact: true });
    const first = await image(page, 'first.png');
    const second = await image(page, 'second.png', '#7c3b20');
    await picker.setInputFiles(first);
    await picker.setInputFiles(second);
    await expect(page.getByRole('img')).toHaveCount(2);
    await page.getByRole('button', { name: '画像 1 を削除' }).click();
    await expect(page.getByRole('img')).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeEnabled();

    let requests = 0;
    await page.route('**/posts', async (route) => {
        requests++;
        expect(route.request().headers()['x-csrf-token']).toBe('composer-test-csrf');
        const payload = route.request().postDataBuffer()!.toString();
        expect(payload).toContain('name="images[]"; filename="second.png"');
        expect(payload).not.toContain('first.png');
        await route.fulfill({ status: 422, json: { message: '投稿できませんでした。もう一度お試しください。' } });
    });
    await page.getByRole('button', { name: 'ポストする' }).click();
    await expect(page.getByRole('alert')).toContainText('もう一度お試しください');
    await expect(page.getByRole('img')).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeEnabled();
    expect(requests).toBe(1);
    await page.getByRole('button', { name: '画像 1 を削除' }).click();
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeDisabled();
});

test('画像の枚数・合計サイズ・形式を検証し、有効な添付は残す', async ({ page }) => {
    await openComposer(page);
    const picker = page.getByLabel('画像を添付', { exact: true });
    const sample = await image(page);
    await picker.setInputFiles(sample);
    await picker.setInputFiles(Array.from({ length: 4 }, () => sample));
    await expect(page.getByRole('alert')).toContainText('4枚まで');
    await expect(page.getByRole('img')).toHaveCount(1);
    await picker.setInputFiles({ name: 'large.png', mimeType: 'image/png', buffer: Buffer.alloc(3_670_017) });
    await expect(page.getByRole('alert')).toContainText('3.5 MiB');
    await expect(page.getByRole('img')).toHaveCount(1);
    await picker.setInputFiles({ name: 'image.gif', mimeType: 'image/gif', buffer: Buffer.from('GIF89a') });
    await expect(page.getByRole('alert')).toContainText('JPEG、PNG、WebP');
    await picker.setInputFiles(Array.from({ length: 3 }, () => sample));
    await expect(page.getByRole('img')).toHaveCount(4);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.getByRole('button', { name: '画像を追加' })).toBeDisabled();
    await page.getByRole('button', { name: '画像 2 を削除' }).click();
    await expect(page.getByRole('button', { name: '画像を追加' })).toBeEnabled();
});

test('送信中の二重操作を防ぎ、成功時に本文と添付をリセットする', async ({ page }) => {
    await openComposer(page);
    await page.getByRole('textbox').fill('送信テスト');
    await page.getByLabel('画像を添付', { exact: true }).setInputFiles(await image(page));
    let finish: (() => void) | undefined;
    const ready = new Promise<void>((resolve) => { finish = resolve; });
    await page.route('**/posts', async (route) => {
        expect(route.request().postDataBuffer()!.toString()).toContain('送信テスト');
        await ready;
        await route.fulfill({ json: { id: 'test-post' } });
    });
    await page.getByRole('button', { name: 'ポストする' }).click();
    await expect(page.getByRole('button', { name: '送信中…' })).toBeDisabled();
    await expect(page.getByRole('textbox')).toBeDisabled();
    await expect(page.getByRole('button', { name: '画像 1 を削除' })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'ログアウト' })).toBeDisabled();
    finish!();
    await expect(page.getByRole('textbox')).toHaveValue('');
    await expect(page.getByRole('img')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeDisabled();
});

test('アバター画像を選ぶとアップロードし、投稿フォームと投稿に反映する', async ({ page }) => {
    const inertiaPage = await openComposer(page);
    const composer = page.getByRole('region', { name: '新規投稿' });
    await expect(composer.locator('.composer-avatar')).toHaveText('な');
    await expect(composer.locator('.composer-avatar img')).toHaveCount(0);

    const picker = page.getByLabel('アバター画像を選択', { exact: true });
    await picker.setInputFiles({ name: 'avatar.gif', mimeType: 'image/gif', buffer: Buffer.from('GIF89a') });
    await expect(page.getByRole('alert')).toContainText('JPEG、PNG、WebP');
    await picker.setInputFiles({ name: 'large.png', mimeType: 'image/png', buffer: Buffer.alloc(3_670_017) });
    await expect(page.getByRole('alert')).toContainText('3.5 MiB');

    const avatar = await image(page, 'avatar.png');
    const url = `data:image/png;base64,${avatar.buffer.toString('base64')}`;
    let requests = 0;
    await page.route('**/owner/avatar', async (route) => {
        requests++;
        expect(route.request().headers()['x-csrf-token']).toBe('composer-test-csrf');
        expect(route.request().postDataBuffer()!.toString('latin1')).toContain('name="image"; filename="avatar.png"');
        if (requests === 1) {
            await route.fulfill({ status: 422, json: { message: '画像には 4096 × 4096 ピクセル以下の JPEG、PNG、WebP を使用してください。' } });
            return;
        }
        inertiaPage.props.ownerIdentity.avatar = url;
        inertiaPage.props.posts = [timelinePost];
        await route.fulfill({ json: { url } });
    });
    await picker.setInputFiles(avatar);
    await expect(page.getByRole('alert')).toContainText('4096 × 4096');
    await expect(composer.locator('.composer-avatar')).toHaveText('な');

    await picker.setInputFiles(avatar);
    await expect(composer.locator('.composer-avatar img')).toHaveAttribute('src', url);
    await expect(page.getByRole('article').locator('.post-avatar img')).toHaveAttribute('src', url);
    await expect(page.getByRole('alert')).toHaveCount(0);
    expect(requests).toBe(2);
});

test('アバター画像が未設定なら投稿にも頭文字を表示する', async ({ page }) => {
    const inertiaPage = await openComposer(page);
    inertiaPage.props.posts = [timelinePost];
    await page.reload();
    await expect(page.getByRole('article').locator('.post-avatar')).toHaveText('な');
    await expect(page.locator('.post-avatar img, .composer-avatar img')).toHaveCount(0);
});

test('公開ページには投稿フォームもログインリンクも表示しない', async ({ page }) => {
    await openComposer(page, false);
    await expect(page.getByRole('region', { name: '新規投稿' })).toHaveCount(0);
    await expect(page.locator('a[href="/login"]')).toHaveCount(0);
});

for (const [name, width, colorScheme] of [['desktop-dark', 1280, 'dark'], ['mobile-light', 390, 'light']] as const) {
    test(`投稿フォームの表示を確認する: ${name}`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await page.emulateMedia({ colorScheme });
        await openComposer(page);
        await page.screenshot({ path: test.info().outputPath(`composer-${name}-empty.png`), fullPage: true });
        await page.getByRole('textbox').fill('今日は少し足をのばして、のんびり散歩。\nこういう時間も大切にしたい。');
        await page.getByLabel('画像を添付', { exact: true }).setInputFiles([
            await image(page), await image(page, 'second.png', '#7c3b20'),
        ]);
        await expect(page.getByRole('img')).toHaveCount(2);
        await expect.poll(() => page.getByRole('img').first().evaluate((image) => (image as HTMLImageElement).naturalWidth)).toBe(800);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
        await page.getByRole('heading').click();
        await page.screenshot({ path: test.info().outputPath(`composer-${name}-images.png`), fullPage: true });
    });
}
