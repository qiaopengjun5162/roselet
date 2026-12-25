-- WeChat mini-program login identity.
--
-- A WeChat account is identified by openid, which only comes from a
-- server-side code2session exchange with the AppSecret. Like wallet_address,
-- it is a credential: once an account is bound to an openid, a public
-- nickname alone must no longer be enough to enter it.
ALTER TABLE users ADD COLUMN wechat_openid TEXT;

CREATE UNIQUE INDEX idx_users_wechat_openid ON users(wechat_openid)
    WHERE wechat_openid IS NOT NULL;
