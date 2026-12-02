import { expect, test, type BrowserContext, type Page } from '@playwright/test';

async function sampleImage(page: Page, name = 'hello.png', colors: [string, string] = ['#e2efff', '#16375c'], label = 'nabe-twitter へようこそ') {
    const base64 = await page.evaluate(({ colors, label }) => {
        const canvas = document.createElement('canvas');
        canvas.width = 320;
        canvas.height = 180;
        const context = canvas.getContext('2d');
        if (!context) throw new Error('Canvas 2D context is unavailable.');
        context.fillStyle = colors[0];
        context.fillRect(0, 0, 320, 180);
        context.fillStyle = colors[1];
        context.font = '24px system-ui';
        context.fillText(label, 16, 96);
        return canvas.toDataURL().split(',')[1];
    }, { colors, label });
    return { name, mimeType: 'image/png', buffer: Buffer.from(base64, 'base64') };
}

async function csrfFor(context: BrowserContext) {
    const response = await context.request.get('/');
    expect(response.ok()).toBeTruthy();
    const cookie = (await context.cookies()).find((cookie) => cookie.name === 'XSRF-TOKEN');
    expect(cookie).toBeDefined();
    return decodeURIComponent(cookie!.value);
}

test('only the owner can enroll and publish; posts and images are public', async ({ page, browser }) => {
    const token = process.env.E2E_OWNER_SETUP_TOKEN;
    if (!token) throw new Error('Set E2E_OWNER_SETUP_TOKEN to the local app’s OWNER_SETUP_TOKEN.');

    const context = page.context();
    const guest = await browser.newContext({ baseURL: test.info().project.use.baseURL, colorScheme: 'dark' });
    const guestHeaders = { Accept: 'application/json', 'X-XSRF-TOKEN': await csrfFor(guest) };
    const setup = '/owner/passkey/setup/options';
    expect((await guest.request.get('/signup')).status()).toBe(404);
    expect((await guest.request.post('/posts', { multipart: { body: 'Guest post' }, headers: guestHeaders })).status()).toBe(401);
    expect((await guest.request.post('/posts', { multipart: { body: 'No CSRF' }, headers: { Accept: 'application/json' } })).status()).toBe(419);
    expect((await guest.request.post(setup, { data: { token: 'wrong-token' }, headers: guestHeaders })).status()).toBe(403);
    expect((await guest.request.get('/posts/0ac42ffd-9504-4bbd-9e4e-acdbdbc64b32')).status()).toBe(404);

    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'タイムライン' })).toBeVisible();
    await expect(page.getByRole('button', { name: '投稿する' })).toHaveCount(0);
    await expect(page.getByText('投稿者メニュー')).toHaveCount(0);
    await expect(page.locator('a[href="/login"]')).toHaveCount(0);
    expect((await guest.request.get('/owner')).status()).toBe(404);

    const authenticator = await context.newCDPSession(page);
    await authenticator.send('WebAuthn.enable');
    await authenticator.send('WebAuthn.addVirtualAuthenticator', {
        options: {
            protocol: 'ctap2',
            transport: 'internal',
            hasResidentKey: true,
            hasUserVerification: true,
            isUserVerified: true,
            automaticPresenceSimulation: true,
        },
    });

    await page.goto('/login');
    await expect(page.getByRole('heading', { name: '投稿者の初回設定' })).toBeVisible();
    await page.getByLabel('セットアップトークン').fill(token);
    await page.getByRole('button', { name: 'パスキーを登録' }).click();
    await expect(page.getByRole('button', { name: '投稿する' })).toBeVisible();
    expect((await guest.request.post(setup, { data: { token }, headers: guestHeaders })).status()).toBe(409);

    await page.getByRole('button', { name: 'ログアウト' }).click();
    await expect(page.getByRole('button', { name: '投稿する' })).toHaveCount(0);
    await page.goto('/login');
    await expect(page.getByRole('heading', { name: '投稿者ログイン' })).toBeVisible();
    await expect(page.getByLabel('セットアップトークン')).toHaveCount(0);
    await page.screenshot({ path: test.info().outputPath('owner-login.png') });
    await page.getByRole('button', { name: 'パスキーでログイン' }).click();
    await expect(page.getByRole('button', { name: '投稿する' })).toBeVisible();

    await page.getByRole('button', { name: '投稿する' }).click();
    await expect(page.getByRole('alert')).toBeVisible();
    const text = 'nabe-twitter の最初の投稿';
    await page.getByLabel('投稿本文').fill(text);
    await page.getByLabel('画像').setInputFiles(await Promise.all([
        sampleImage(page),
        sampleImage(page, 'second.png', ['#cfecdb', '#204f3c'], '画像のプレビュー'),
        sampleImage(page, 'third.png', ['#f6dfd6', '#6d382a'], '3 枚目の添付画像'),
    ]));
    await page.getByRole('button', { name: '投稿する' }).click();
    await expect(page.getByText(text)).toBeVisible();
    await expect.poll(() => page.getByRole('img', { name: '添付画像 1' }).evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);

    const publicPage = await guest.newPage();
    await publicPage.goto('/');
    const post = publicPage.getByRole('article').filter({ hasText: text });
    await expect(post).toBeVisible();
    await expect(post.getByText('なべ', { exact: true })).toBeVisible();
    await expect(post.getByText('@nabe', { exact: true })).toBeVisible();
    await expect(publicPage.getByRole('complementary', { includeHidden: true })).toHaveCount(0);
    await expect(publicPage.getByRole('button', { name: '投稿する' })).toHaveCount(0);
    await expect(post.getByRole('img')).toHaveCount(3);
    await expect.poll(() => post.getByRole('img', { name: '添付画像 1' }).evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);
    await publicPage.screenshot({ path: test.info().outputPath('public-timeline.png') });
    await post.getByRole('img', { name: '添付画像 1' }).click();
    await expect(publicPage).toHaveURL('/');
    const body = (await post.getByText(text, { exact: true }).boundingBox())!;
    await publicPage.mouse.move(body.x + 2, body.y + body.height / 2);
    await publicPage.mouse.down();
    await publicPage.mouse.move(body.x + 80, body.y + body.height / 2, { steps: 5 });
    await publicPage.mouse.up();
    await expect.poll(() => publicPage.evaluate(() => window.getSelection()?.toString())).toContain('abe');
    await expect(publicPage).toHaveURL('/');
    await publicPage.evaluate(() => window.getSelection()?.removeAllRanges());
    await post.click({ position: { x: 6, y: 6 } });
    await expect(publicPage).toHaveURL(/\/posts\/[\da-f-]+$/);
    await publicPage.getByRole('link', { name: 'タイムラインに戻る' }).click();
    await expect(publicPage).toHaveURL('/');
    await post.getByRole('link').click();
    await expect(publicPage).toHaveURL(/\/posts\/[\da-f-]+$/);
    await expect(publicPage.getByRole('heading', { name: '投稿', exact: true })).toBeVisible();
    await expect(publicPage.getByRole('complementary', { includeHidden: true })).toHaveCount(0);
    await expect(publicPage.getByText('投稿者メニュー')).toHaveCount(0);
    await expect(publicPage.locator('a[href="/login"]')).toHaveCount(0);
    await expect(publicPage.getByText(text)).toBeVisible();
    await expect.poll(() => publicPage.getByRole('img', { name: '添付画像 1' }).evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);
    const postUrl = publicPage.url();
    const firstImage = await publicPage.getByRole('img', { name: '添付画像 1' }).getAttribute('src');
    expect(firstImage).toMatch(/^https?:\/\/[^/]+\/storage\/v1\/object\/public\/post-images\/[^/]+\/0\.png$/);
    const imageResponse = await guest.request.get(postUrl);
    expect(imageResponse.ok()).toBeTruthy();
    const imageHead = (await imageResponse.text()).split('</head>')[0];
    expect(imageHead).toContain(`<meta property="og:title" content="${text}">`);
    expect(imageHead).toContain(`<meta property="og:description" content="${text}">`);
    expect(imageHead).toContain('<meta property="og:site_name" content="nabe-twitter">');
    expect(imageHead).toContain(`<meta property="og:url" content="${postUrl}">`);
    expect(imageHead).toContain('<meta property="og:type" content="article">');
    expect(imageHead).toContain(`<meta property="og:image" content="${firstImage}">`);
    expect(imageHead.match(/property="og:image"/g)).toHaveLength(1);
    expect(imageHead).toContain('<meta name="twitter:card" content="summary_large_image">');
    await publicPage.screenshot({ path: test.info().outputPath('public-post.png') });
    await publicPage.reload();
    await expect(publicPage.getByText(text)).toBeVisible();
    await publicPage.getByRole('link', { name: 'タイムラインに戻る' }).click();
    await expect(publicPage.getByRole('heading', { name: 'タイムライン' })).toBeVisible();

    const plainPost = await context.request.post('/posts', {
        multipart: { body: `"&<>\n${'鍋'.repeat(160)}` },
        headers: { Accept: 'application/json', 'X-XSRF-TOKEN': await csrfFor(context) },
    });
    expect(plainPost.ok()).toBeTruthy();
    const { id } = await plainPost.json() as { id: string };
    const plainResponse = await guest.request.get(`/posts/${id}`);
    expect(plainResponse.ok()).toBeTruthy();
    const plainHead = (await plainResponse.text()).split('</head>')[0];
    const escapedPrefix = '&quot;&amp;&lt;&gt; ';
    expect(plainHead).toContain(`<meta property="og:title" content="${escapedPrefix}${'鍋'.repeat(64)}…">`);
    expect(plainHead).toContain(`<meta property="og:description" content="${escapedPrefix}${'鍋'.repeat(154)}…">`);
    expect(plainHead).not.toContain('property="og:image"');
    expect(plainHead).toContain('<meta name="twitter:card" content="summary">');
    await guest.close();
});
