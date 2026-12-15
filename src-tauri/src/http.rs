use super::*;
use reqwest::{redirect::Policy, RequestBuilder, Response, Url};

#[derive(Clone, Copy)]
pub(super) enum Redirects {
    Api,
    Public,
}

impl Redirects {
    fn permits(self, first: &Url, next: &Url) -> bool {
        // 测试用明文回环服务，不允许从 HTTPS 降级，即使目标是回环地址。
        #[cfg(test)]
        let local = |url: &Url| {
            url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        };
        #[cfg(test)]
        let secure = next.scheme() == "https" || local(first) && local(next);
        #[cfg(not(test))]
        let secure = next.scheme() == "https";
        secure
            && next.username().is_empty()
            && next.password().is_none()
            && (matches!(self, Self::Public) || first.origin() == next.origin())
    }

    pub(super) fn client(self) -> AppResult<reqwest::Client> {
        let builder = reqwest::Client::builder()
            .user_agent("SDV-Mod-Manager/1.0")
            .redirect(self.policy(5))
            .https_only(matches!(self, Self::Public) && !cfg!(test))
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(90));
        #[cfg(test)]
        let builder = builder.no_proxy();
        Ok(builder.build()?)
    }

    pub(super) fn policy(self, max_hops: usize) -> Policy {
        Policy::custom(move |attempt| {
            // 第一次跳转时 previous 已包含初始请求。每一跳都与初始源比较，禁止转发自定义 apikey。
            let chain = attempt.previous();
            if chain.len() <= max_hops
                && chain
                    .first()
                    .is_some_and(|first| self.permits(first, attempt.url()))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        })
    }
}

// error_for_status 只处理 4xx/5xx。保留调用方对鉴权、限流及内容审核错误的特殊处理。
pub(super) trait RequestExt {
    async fn send_checked(self) -> AppResult<Response>;
}
impl RequestExt for RequestBuilder {
    async fn send_checked(self) -> AppResult<Response> {
        let response = self.send().await?;
        if response.status().is_redirection() {
            return Err(AppError::new(
                "NETWORK_ERROR",
                format!("未跟随 HTTP {} 重定向", response.status().as_u16()),
            ));
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redirect_policy_rejects_downgrades_and_confines_api_credentials() {
        let url = |s: &str| Url::parse(s).unwrap();
        let start = url("https://api.example.invalid/old");
        let cdn = url("https://cdn.example.invalid/cover");
        for scope in [Redirects::Api, Redirects::Public] {
            assert!(scope.permits(&start, &url("https://api.example.invalid/new")));
            assert!(!scope.permits(&start, &url("http://api.example.invalid/new")));
            assert!(!scope.permits(&start, &url("http://localhost/")));
        }
        assert!(!Redirects::Api.permits(&start, &cdn));
        assert!(!Redirects::Api.permits(&start, &url("https://api.example.invalid:9443/")));
        assert!(Redirects::Public.permits(&start, &cdn));
        let release = url("https://github.com/org/repo/releases/download/1/mod.zip");
        let asset = url("https://objects.githubusercontent.com/mod.zip");
        let insecure = url("http://objects.githubusercontent.com/mod.zip");
        assert!(Redirects::Public.permits(&release, &asset));
        assert!(!Redirects::Public.permits(&release, &insecure));
        assert!(!Redirects::Public.permits(&asset, &insecure));
    }
}
