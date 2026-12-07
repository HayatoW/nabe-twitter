# nabe-twitter

[![Built by Devin](https://raw.githubusercontent.com/club-cog/built-by-devin/main/badges/built-by-devin.svg)](https://devin.ai)

なべだけが投稿できる公開タイムラインです。タイムラインと個別の投稿は、アカウントなしで閲覧できます。投稿者の認証にはパスキーを使用します。一般ユーザー登録、下書き、RSS はありません。

## ローカルでの起動

Rust 1.99 以上、Node.js 24 LTS、Docker、[Supabase CLI](https://supabase.com/docs/guides/local-development/cli/getting-started) が必要です。リポジトリのルートで実行してください。

```sh
npm ci
npm run build
npx supabase@3.5.0 start
cp .env.example .env
```

`npx supabase@3.5.0 status -o env` の出力を確認し、`.env` の `DATABASE_URL` に `DB_URL`、`SUPABASE_URL` に `API_URL`、`SUPABASE_SERVICE_ROLE_KEY` に `SERVICE_ROLE_KEY` を設定してください。`APP_KEY` には `base64:` に続けて `openssl rand -base64 32` の出力を設定し、`OWNER_SETUP_TOKEN` には `openssl rand -hex 32` で別の値を生成して設定してください。

```sh
cargo run --locked
```

[http://localhost:8000](http://localhost:8000) が公開タイムラインです。投稿者は [http://localhost:8000/login](http://localhost:8000/login) を直接開いてください（`127.0.0.1` ではパスキーを登録できません）。初回だけセットアップトークンでパスキーを登録し、以降は同じページからパスキーでログインします。タイムラインと投稿ページからログインへのリンクは表示されません。初回設定後はトークンを削除してください。パスワード、バックアップコード、公開の復旧手段はないため、登録したパスキーを利用できる状態で保管してください。

投稿にはテキストと最大4枚の画像（JPEG、PNG、WebP）を添付できます。テキストのみ、画像のみの投稿も可能です。Vercel のリクエスト上限に合わせて、画像の合計サイズは 3.5 MiB までです。

### ブラウザテスト

投稿フォームだけの回帰テストは、認証済みの Inertia ページと投稿 API のモックを使い、ローカル DB なしで実行できます。空投稿・文字数上限、画像の追加・削除・上限、送信中の操作防止とエラー後の入力保持、およびダーク／ライト・モバイル表示を検証します。

```sh
npx playwright install chromium
npm run test:composer
```

投稿者が未登録の新しい**ローカル**データベースを使ってください。ローカルのデータを消去してよい場合に限り、`npx supabase@3.5.0 db reset --local` で初期化できます。アプリを起動した状態で実行します。

```sh
npx playwright install chromium
E2E_OWNER_SETUP_TOKEN='<ローカルのセットアップトークン>' npm run test:e2e
```

Chromium の仮想認証器とローカルの Supabase データベースおよび Storage を使います。未認証ユーザーによる投稿の拒否、パスキーの初回登録と再登録の拒否、ログアウトとログイン、および画像付き投稿を未認証の閲覧者が両画面で読めることを確認します。

## Vercel Hobby と Supabase へのデプロイ

1. 専用の Supabase プロジェクトを作成します。このリポジトリで `npx supabase@3.5.0 login`、`npx supabase@3.5.0 link --project-ref <ref>`、`npx supabase@3.5.0 config push --remote=<ref>`、`npx supabase@3.5.0 db push --remote=<ref>` の順に実行します。`<ref>` は本番のプロジェクト参照 ID です。`db push` で `--remote` を省略するとローカル DB が対象になります。データベース、Storage バケット、ローカルサービスの設定は `supabase/config.jsonc` および SQL マイグレーションで管理します。アプリのテーブルは Supabase の公開 REST API に公開しません。画像は公開 URL で閲覧でき、未認証のアップロードは禁止です。Supabase Auth は使用しません。
2. 専用の Vercel Hobby プロジェクトでプリセットに **Container** を指定します。ルートの `Dockerfile` が React のアセットと Laravel Rust サーバーをビルドします。サーバーは `vercel.json` の `regions` で指定した東京（`hnd1`）で動きます。DB との往復を短くするため、Supabase プロジェクトと同じリージョンにしてください。デプロイする前に、次の本番用環境変数を設定してください。

   | 変数 | 値 |
   | --- | --- |
   | `PORT` | `8080` |
   | `APP_NAME` | `nabe-twitter` |
   | `APP_URL` | 固定の本番 HTTPS オリジン（例: `https://nabe-twitter.vercel.app`） |
   | `APP_KEY` | 上記の方法で新しく生成した本番専用の `base64:` キー |
   | `DB_CONNECTION` | `postgres` |
   | `DATABASE_URL` | Supabase の **Session mode** プーラーの接続文字列（ポート 5432、`sslmode=require` を指定） |
   | `SUPABASE_URL` | プロジェクトの HTTPS API URL |
   | `SUPABASE_SERVICE_ROLE_KEY` | プロジェクトのサーバー専用の従来型 `service_role` JWT |
   | `OWNER_SETUP_TOKEN` | 新しく生成した本番専用のランダムトークン |
   | `TURNSTILE_SITE_KEY` | Cloudflare Turnstile の公開サイトキー（Managed、本番ホスト名のみ許可） |
   | `TURNSTILE_SECRET_KEY` | Cloudflare Turnstile のサーバー専用シークレットキー |
   | `TURNSTILE_HOSTNAMES` | 検証で許可するホスト名（カンマ区切り。本番は `nabe-twitter.vercel.app`） |
   | `SENTRY_DSN` | 任意。Rust サーバー用の Sentry DSN |
   | `SENTRY_FRONTEND_DSN` | 任意。ブラウザーに渡す公開用の Sentry DSN |

3. デプロイ後は `APP_URL` の `/login` を開き、投稿者のパスキーを登録してください。登録後は Vercel からセットアップトークンを削除し、再デプロイしてください。プレビューデプロイには本番の認証情報を設定しないでください。パスキーは本番ホスト名にひも付くため、登録前にホスト名を決めてください。

認証情報は Git にコミットしたり、React のバンドルに含めたりしないでください。

### GitHub 連携による本番デプロイ

PR では GitHub Actions が Rust のテスト、フロントエンドの lint、TypeScript の型チェック、ビルドに加え、Supabase の生成型がマイグレーションと一致することを確認します。本番デプロイには Vercel と Supabase の公式 GitHub 連携を使い、Actions シークレットは不要です。

Dependabot は Cargo、npm、Docker、GitHub Actions の依存関係を毎週確認し、更新 PR を作成します。

連携は、本番に反映してよいアプリのコードが `main` に入ってから設定してください。

- **Vercel:** 既存の [nabe-twitter の Settings → Git](https://vercel.com/irreversible/nabe-twitter/settings/git) で **Connect Git Repository** を選びます。求められた場合は GitHub で Vercel アプリに `HayatoW/nabe-twitter` のアクセスを許可し、そのリポジトリを接続してください。**Settings → Environments → Production** で本番ブランチを `main` にします。ルートの `vercel.json` と `Dockerfile` を使い、Git 連携では `main` のみをデプロイします。
- **Supabase:** 既存の [nabe-twitter の Project Settings → Integrations](https://supabase.com/dashboard/project/ybbhgrypbbdaecdxpohf/settings/integrations) で **Authorize GitHub** を選びます。GitHub で Supabase に `HayatoW/nabe-twitter` のアクセスを許可し、そのリポジトリを選択してください。**Working directory** は `.`、**Deploy to production** はオン、**Automatic branching** はオフにして **Enable integration** を押します。無料プランでも `main` の本番デプロイは利用できます。

Supabase 連携は `supabase/migrations/` の未適用マイグレーションを実行します。`post-images` バケットの定義は SQL マイグレーションに含まれるため、別途作成する必要はありません。本番の Auth や API の設定は既定では同期されません。それらを変更する場合は `supabase/config.jsonc` を更新し、上記の手順で `config push --remote=<ref>` を実行してください。

Vercel と Supabase は独立してデプロイするため、実行順序は保証されません。アプリが新しい DB スキーマに依存する変更は、先に後方互換のマイグレーションを適用してください。

## Sentry にエラーを送信する（任意）

ローカルでは `.env`、本番では Vercel の環境変数で設定します。`SENTRY_DSN` を設定すると Laravel Rust のサーバーエラーを、`SENTRY_FRONTEND_DSN` を設定すると React やブラウザーの未処理エラーを送信します。両方とも省略でき、未設定の側からは送信しません。ブラウザー用に設定するのは公開用 DSN だけです。Sentry の認証トークンは不要です。

`SENTRY_DSN` を設定すると、サーバーはリクエストの 10% についてトレース（ルートごとの処理時間と、フレームワーク経由の DB クエリ）も同じ Sentry プロジェクトへ OTLP で送信します。どのリクエストを残すかはサーバーが乱数で決め、外部から届く `traceparent` には左右されません。`OTEL_SDK_DISABLED=true` または `OTEL_TRACES_EXPORTER=none` で止められ、`OTEL_EXPORTER_OTLP_ENDPOINT` を設定すると送信先とサンプリングは `OTEL_*` の設定に従います。トレースにはリクエストのパスと SQL 文が含まれ、バインド値は含まれません。

サーバーは HTTP ステータスとソースコード上の発生箇所を送信します。リクエスト本文や認証情報を送信しません。ブラウザーから送信するイベントからはリクエスト情報、ユーザー情報、操作履歴を除外しています。

## フロントエンド

Inertia + React と TypeScript（strict モード）で X 風のタイムラインを表示します。アバターは [UI SDK](https://ui-sdk.dev)、ボタンは [shadcn/ui](https://ui.shadcn.com) のコンポーネントを元にしています。配色は OS のダーク／ライト設定に従います。`npm run lint` で [shadcn-ui/lint](https://github.com/shadcn-ui/lint)、`npm run typecheck` で型チェックを実行します。

### 匿名のいいねと返信

アカウントなしで投稿や返信にいいねでき、返信はスレッド形式で公開されます。ゲストはブラウザにつき初回のいいねでボット確認が必要です。確認済みの匿名ブラウザ識別子は暗号化 Cookie に保存されるため、セッションが切れてもいいねの状態を維持できます。Cookie の有効期間は最後の書き込みから最大400日で、削除すると別のブラウザとして扱われます。返信には毎回確認があり、同じブラウザからは1分に1件・24時間に20件までです。返信はプレーンテキストのみで、任意の表示名は30文字まで、本文は280文字までです。投稿者の「なべ」（`@nabe`）はボット確認なしで参加でき、返信の枝を非表示にできます。

本番では [Cloudflare Turnstile](https://developers.cloudflare.com/turnstile/) の Free プランで Managed ウィジェットを作り、本番ホスト名だけを許可して両方のキーと `TURNSTILE_HOSTNAMES` を設定してください。検証結果のホスト名は設定値と完全一致する必要があります。本番でキーや許可ホスト名が未設定の場合はゲストの書き込みだけを無効にします。非本番の localhost では両方のキーを未設定にすると公式テスト用キーを使います。テスト用キーは本番では利用できません。

### Supabase の型生成

マイグレーションを変更したら、ローカル DB に反映したうえで `npm run types:supabase` を実行し、生成された `resources/js/types/database.ts` をマイグレーションと一緒にコミットしてください。型生成はローカルの `nabe_twitter` スキーマを参照し、本番 DB には接続しません。

```sh
npx supabase@3.5.0 db start
npx supabase@3.5.0 db push
npm run types:supabase
```

## ライセンス

[MIT ライセンス](LICENSE)で公開しています。
