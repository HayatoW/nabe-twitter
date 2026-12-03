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
    let guestHeaders = { Accept: 'application/json', 'X-XSRF-TOKEN': await csrfFor(guest) };
    const setup = '/owner/passkey/setup/options';
    expect((await guest.request.get('/signup')).status()).toBe(404);
    expect((await guest.request.post('/posts', { multipart: { body: 'Guest post' }, headers: guestHeaders })).status()).toBe(401);
    expect((await guest.request.post('/posts', { multipart: { body: 'No CSRF' }, headers: { Accept: 'application/json' } })).status()).toBe(419);
    expect((await guest.request.post(setup, { data: { token: 'wrong-token' }, headers: guestHeaders })).status()).toBe(403);
    expect((await guest.request.get('/posts/0ac42ffd-9504-4bbd-9e4e-acdbdbc64b32')).status()).toBe(404);

    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'タイムライン' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'ポストする' })).toHaveCount(0);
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
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeVisible();
    expect((await guest.request.post(setup, { data: { token }, headers: guestHeaders })).status()).toBe(409);

    await Promise.all([
        page.waitForEvent('framenavigated', (frame) => frame === page.mainFrame() && new URL(frame.url()).pathname === '/'),
        page.getByRole('button', { name: 'ログアウト' }).click(),
    ]);
    await expect(page.getByRole('button', { name: 'ポストする' })).toHaveCount(0);
    await page.goto('/login');
    await expect(page.getByRole('heading', { name: '投稿者ログイン' })).toBeVisible();
    await expect(page.getByLabel('セットアップトークン')).toHaveCount(0);
    await page.screenshot({ path: test.info().outputPath('owner-login.png') });
    await page.getByRole('button', { name: 'パスキーでログイン' }).click();
    await expect(page.getByRole('button', { name: 'ポストする' })).toBeVisible();

    await expect(page.getByRole('button', { name: 'ポストする' })).toBeDisabled();
    const text = 'nabe-twitter の最初の投稿';
    await page.getByLabel('投稿本文').fill(text);
    await page.getByLabel('画像を添付', { exact: true }).setInputFiles(await Promise.all([
        sampleImage(page),
        sampleImage(page, 'second.png', ['#cfecdb', '#204f3c'], '画像のプレビュー'),
        sampleImage(page, 'third.png', ['#f6dfd6', '#6d382a'], '3 枚目の添付画像'),
    ]));
    await page.getByRole('button', { name: 'ポストする' }).click();
    await expect(page.getByText(text)).toBeVisible();
    await expect.poll(() => page.getByRole('img', { name: '添付画像 1' }).evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);

    expect((await guest.request.post('/owner/avatar', { multipart: { image: await sampleImage(page) }, headers: guestHeaders })).status()).toBe(401);
    const composerAvatar = page.locator('.composer-avatar');
    await expect(composerAvatar).toHaveText('な');
    await expect(page.getByRole('article').filter({ hasText: text }).locator('.post-avatar')).toHaveText('な');
    await page.getByLabel('アバター画像を選択', { exact: true }).setInputFiles(await sampleImage(page, 'avatar.png', ['#f4c95d', '#3b2f0b'], 'なべ'));
    await expect.poll(() => composerAvatar.locator('img').evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);
    const avatarUrl = await composerAvatar.locator('img').getAttribute('src');
    expect(avatarUrl).toMatch(/^https?:\/\/[^/]+\/storage\/v1\/object\/public\/post-images\/avatars\/[\da-f-]+\.png$/);
    await expect(page.getByRole('article').filter({ hasText: text }).locator('.post-avatar img')).toHaveAttribute('src', avatarUrl!);
    await page.screenshot({ path: test.info().outputPath('owner-avatar.png') });

    const publicPage = await guest.newPage();
    await publicPage.goto('/');
    const post = publicPage.getByRole('article').filter({ hasText: text });
    await expect(post).toBeVisible();
    await expect.poll(() => post.locator('.post-avatar img').evaluate((img) => img instanceof HTMLImageElement ? img.naturalWidth : 0)).toBe(320);
    await expect(publicPage.getByLabel('アバター画像を選択', { exact: true })).toHaveCount(0);
    await expect(post.getByText('なべ', { exact: true })).toBeVisible();
    await expect(post.getByText('@nabe', { exact: true })).toBeVisible();
    await expect(publicPage.getByRole('complementary', { includeHidden: true })).toHaveCount(0);
    await expect(publicPage.getByRole('button', { name: 'ポストする' })).toHaveCount(0);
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
    await post.locator('.post-avatar img').click();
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

    const path = new URL(postUrl).pathname;
    const likePath = path + '/like';
    const replyPath = path + '/replies';
    expect((await guest.request.put(likePath, { headers: { Accept: 'application/json' } })).status()).toBe(419);
    expect((await guest.request.put(likePath, { headers: guestHeaders })).status()).toBe(422);
    const guestReply = 'ゲストからの返信 <b>テキスト</b>';
    expect((await guest.request.post(replyPath, { headers: guestHeaders, data: { body: guestReply } })).status()).toBe(422);

    await publicPage.goto('/');
    const like = post.getByRole('button', { name: 'いいね 0件' });
    await like.click();
    await expect(post.getByRole('button', { name: 'いいね 1件' })).toHaveAttribute('aria-pressed', 'true');
    for (let i = 0; i < 2; i++) {
        expect((await guest.request.put(likePath, { headers: guestHeaders })).status()).toBe(204);
    }
    await publicPage.reload();
    await expect(post.getByRole('button', { name: 'いいね 1件' })).toHaveAttribute('aria-pressed', 'true');
    const browserCookie = (await guest.cookies()).find((cookie) => cookie.name === 'nabe_twitter_browser');
    expect(browserCookie).toMatchObject({ httpOnly: true, secure: true, sameSite: 'Lax' });
    expect(browserCookie!.expires).toBeGreaterThan(Date.now() / 1000 + 390 * 24 * 60 * 60);
    await guest.clearCookies({ name: /^(?!nabe_twitter_browser$).+/ });
    expect((await guest.cookies()).map((cookie) => cookie.name)).toEqual(['nabe_twitter_browser']);
    guestHeaders = { Accept: 'application/json', 'X-XSRF-TOKEN': await csrfFor(guest) };
    await publicPage.reload();
    await expect(post.getByRole('button', { name: 'いいね 1件' })).toHaveAttribute('aria-pressed', 'true');
    expect((await guest.request.put(likePath, { headers: guestHeaders })).status()).toBe(204);
    await post.getByRole('button', { name: 'いいね 1件' }).click();
    await expect(like).toHaveAttribute('aria-pressed', 'false');
    await like.click();
    await expect(post.getByRole('button', { name: 'いいね 1件' })).toHaveAttribute('aria-pressed', 'true');

    await publicPage.goto(postUrl);
    await expect(publicPage.getByRole('button', { name: 'いいね 1件' })).toHaveAttribute('aria-pressed', 'true');
    expect((await guest.request.post(replyPath, { headers: guestHeaders, data: { body: guestReply } })).status()).toBe(422);
    await publicPage.getByRole('textbox', { name: '返信本文' }).fill(guestReply);
    await publicPage.getByRole('button', { name: '返信する' }).click();
    await expect(publicPage).toHaveURL(/\/replies\/[\da-f-]+$/);
    const guestReplyUrl = publicPage.url();
    const guestReplyPath = new URL(guestReplyUrl).pathname;
    const guestReplyId = guestReplyPath.split('/').at(-1);
    const publicReply = publicPage.getByRole('article').filter({ hasText: guestReply });
    await expect(publicReply.getByText('匿名', { exact: true })).toBeVisible();
    await expect(publicReply.getByText(guestReply, { exact: true })).toBeVisible();
    await expect(publicReply.locator('b')).toHaveCount(0);
    expect((await guest.request.delete(guestReplyPath, { headers: guestHeaders })).status()).toBe(401);

    await page.goto(guestReplyUrl);
    const ownerReplyTarget = page.getByRole('article').filter({ hasText: guestReply });
    await ownerReplyTarget.getByRole('button', { name: 'いいね 0件' }).click();
    await expect(ownerReplyTarget.getByText('なべがいいね')).toBeVisible();
    const ownerReply = '投稿者からの返信';
    await page.getByRole('textbox', { name: '返信本文' }).fill(ownerReply);
    await page.getByRole('button', { name: '返信する' }).click();
    await expect(page.getByRole('article').filter({ hasText: ownerReply }).getByText('@nabe', { exact: true })).toBeVisible();
    const ownerReplyUrl = page.url();
    expect(ownerReplyUrl).not.toBe(guestReplyUrl);
    await expect(page.getByRole('region', { name: '返信元' }).getByText(guestReply, { exact: true })).toBeVisible();
    await publicPage.reload();
    await expect(publicReply.getByText('なべがいいね')).toBeVisible();
    await expect(publicPage.getByRole('region', { name: '返信一覧' }).getByText(ownerReply)).toBeVisible();
    await expect(publicPage.getByRole('article').filter({ hasText: ownerReply }).locator('.post-avatar img')).toHaveAttribute('src', avatarUrl!);
    await expect(publicReply.locator('.post-avatar img')).toHaveCount(0);
    await publicPage.screenshot({ path: test.info().outputPath('reply-avatars.png') });

    const anotherGuest = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    const anotherHeaders = { Accept: 'application/json', 'X-XSRF-TOKEN': await csrfFor(anotherGuest) };
    const nested = await anotherGuest.request.post(replyPath, {
        headers: anotherHeaders,
        data: { body: '別のゲストからの返信', parent_reply_id: guestReplyId, token: 'XXXX.DUMMY.TOKEN.XXXX', display_name: '訪問者' },
    });
    expect(nested.ok()).toBeTruthy();
    const { id: nestedId } = await nested.json() as { id: string };
    const limited = await anotherGuest.request.post(replyPath, {
        headers: anotherHeaders, data: { body: '早すぎる返信', token: 'XXXX.DUMMY.TOKEN.XXXX' },
    });
    expect(limited.status()).toBe(429);
    await publicPage.reload();
    await expect(publicPage.getByRole('region', { name: '返信一覧' }).getByText('訪問者', { exact: true })).toBeVisible();
    await anotherGuest.close();

    page.once('dialog', (dialog) => dialog.accept());
    await ownerReplyTarget.getByRole('button', { name: '非表示' }).click();
    await expect(page).toHaveURL(postUrl);
    await expect(page.getByText(guestReply, { exact: true })).toHaveCount(0);
    expect((await guest.request.get(guestReplyUrl)).status()).toBe(404);
    expect((await guest.request.get(ownerReplyUrl)).status()).toBe(404);
    expect((await guest.request.get('/replies/' + nestedId)).status()).toBe(404);
    expect((await guest.request.put(guestReplyPath + '/like', { headers: guestHeaders })).status()).toBe(404);
    await guest.close();
});
