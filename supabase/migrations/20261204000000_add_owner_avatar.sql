-- 投稿者のアバター画像。post-images バケット内のオブジェクトキーで、未設定なら頭文字を表示する。
alter table nabe_twitter.owner add column avatar_key text;
