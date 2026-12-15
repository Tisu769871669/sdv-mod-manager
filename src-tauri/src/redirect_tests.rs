use super::*;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    thread,
    time::Duration,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfixture";

#[test]
fn download_refuses_untrusted_plain_http_redirect() -> Result {
    let t = tempfile::tempdir()?;
    let source = TcpListener::bind("127.0.0.1:0")?;
    // Keep both endpoints local, but outside the test-only HTTP allowlist at the destination.
    let target = TcpListener::bind("127.0.0.2:0")?;
    target.set_nonblocking(true)?;
    let url = format!("http://{}/file.zip", source.local_addr()?);
    let destination = format!("http://{}/asset.zip", target.local_addr()?);
    let handle = serve(source, vec![("302 Found", destination, b"")], false);
    let client = github_client::download_client(Duration::from_millis(500))?;
    let error = block(github_client::download(&client, &url, t.path())).unwrap_err();
    handle.join().unwrap()?;
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(error.error, "NETWORK_ERROR");
    assert!(error.message.contains("302"));
    assert_eq!(fs::read_dir(t.path())?.count(), 0);
    Ok(())
}

#[test]
fn downloads_follow_cross_origin_redirects_up_to_ten_hops() -> Result {
    let client = github_client::download_client(Duration::from_secs(3))?;
    for hops in [10, 11] {
        let t = tempfile::tempdir()?;
        let start = TcpListener::bind("127.0.0.1:0")?;
        let cdn = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/file.zip", start.local_addr()?);
        let target = format!("http://{}/asset.zip", cdn.local_addr()?);
        let first = serve(start, vec![("302 Found", target.clone(), b"")], false);
        let mut chain: Vec<(&str, String, &[u8])> = (1..hops)
            .map(|_| ("302 Found", target.clone(), &[][..]))
            .collect();
        if hops == 10 {
            chain.push(("200 OK", String::new(), b"complete"));
        }
        let rest = serve(cdn, chain, false);
        let result = block(github_client::download(&client, &url, t.path()));
        first.join().unwrap()?;
        rest.join().unwrap()?;
        if hops == 10 {
            assert_eq!(fs::read(result?)?, b"complete");
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.error, "NETWORK_ERROR");
            assert!(error.message.contains("302"));
            assert_eq!(fs::read_dir(t.path())?.count(), 0);
        }
    }
    Ok(())
}

// 响应由测试预先排好。只核对模拟请求头是否存在，不把内容写进日志。
fn serve(
    listener: TcpListener,
    responses: Vec<(&'static str, String, &'static [u8])>,
    expect_key: bool,
) -> thread::JoinHandle<Result> {
    thread::spawn(move || {
        for (code, location, body) in responses {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(Duration::from_secs(3)))?;
            let mut reader = BufReader::new(&socket);
            let mut key = false;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line)? == 0 || line == "\r\n" {
                    break;
                }
                key |= line
                    .split_once(':')
                    .is_some_and(|(k, _)| k.eq_ignore_ascii_case("apikey"));
            }
            assert_eq!(key, expect_key);
            write!(
                socket,
                "HTTP/1.1 {code}\r\nConnection: close\r\nContent-Length: {}\r\n",
                body.len()
            )?;
            if !location.is_empty() {
                write!(socket, "Location: {location}\r\n")?;
            }
            socket.write_all(b"\r\n")?;
            socket.write_all(body)?;
        }
        Ok(())
    })
}

#[test]
fn github_same_origin_301_returns_final_json() -> Result {
    let (_t, e) = sandbox()?;
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = format!(
        "http://{}/repos/old/repo/releases/latest",
        server.local_addr()?
    );
    let handle = serve(
        server,
        vec![
            (
                "301 Moved Permanently",
                "/repos/new/repo/releases/latest".into(),
                br#"{"message":"Moved Permanently"}"#,
            ),
            (
                "200 OK",
                String::new(),
                br#"{"tag_name":"v2.7.0","assets":[]}"#,
            ),
        ],
        false,
    );
    let json: Value = block(async {
        e.http
            .get(url)
            .send_checked()
            .await?
            .error_for_status()?
            .json()
            .await
            .map_err(AppError::from)
    })?;
    assert_eq!(json["tag_name"], "v2.7.0");
    handle.join().unwrap()
}

#[test]
fn nexus_cross_host_redirect_never_reaches_target() -> Result {
    let (_t, e) = sandbox()?;
    let source = TcpListener::bind("127.0.0.1:0")?;
    let target = TcpListener::bind("127.0.0.1:0")?;
    target.set_nonblocking(true)?;
    let url = format!(
        "http://localhost:{}/v1/users/validate.json",
        source.local_addr()?.port()
    );
    let destination = format!("http://{}/other", target.local_addr()?);
    let handle = serve(
        source,
        vec![(
            "307 Temporary Redirect",
            destination,
            br#"{"is_premium":true}"#,
        )],
        true,
    );
    let error = block(
        e.http
            .get(url)
            .header("apikey", "synthetic")
            .timeout(Duration::from_secs(3))
            .send_checked(),
    )
    .unwrap_err();
    assert_eq!(error.error, "NETWORK_ERROR");
    assert!(error.message.contains("307"));
    handle.join().unwrap()?;
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    Ok(())
}

#[test]
fn thumbnail_follows_cdn_up_to_five_hops_and_rejects_sixth() -> Result {
    let (_t, e) = sandbox()?;
    for hops in [5, 6] {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let addr = server.local_addr()?;
        let mut responses: Vec<(&str, String, &[u8])> = (1..=hops)
            .map(|n| {
                (
                    "302 Found",
                    format!("http://{addr}/{n}"),
                    b"\x89PNG\r\n\x1a\nwrong" as &[u8],
                )
            })
            .collect();
        if hops == 5 {
            responses.push(("200 OK", String::new(), PNG));
        }
        let handle = serve(server, responses, false);
        let url = format!("http://localhost:{}/cover", addr.port());
        if hops == 5 {
            let result = e.cache_thumbnails(vec![("5".into(), url)], None)?;
            assert_eq!(result, (1, 0));
            assert_eq!(fs::read(e.root.join("thumbnails/nexus_5.png"))?, PNG);
        } else {
            // 必须是第六次重定向被拒绝，不能把服务关闭导致的连接错误当作上限生效。
            let error = block(e.images.get(url).send_checked()).unwrap_err();
            assert_eq!(error.error, "NETWORK_ERROR");
            assert!(error.message.contains("302"));
        }
        handle.join().unwrap()?;
    }
    Ok(())
}

#[test]
fn unhandled_3xx_cannot_be_json_or_cached_image() -> Result {
    let (_t, e) = sandbox()?;
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/no-location", server.local_addr()?);
    let handle = serve(
        server,
        vec![
            (
                "301 Moved Permanently",
                String::new(),
                br#"{"tag_name":"wrong"}"#,
            ),
            ("302 Found", String::new(), PNG),
        ],
        false,
    );
    assert_eq!(
        block(e.http.get(&url).send_checked()).unwrap_err().error,
        "NETWORK_ERROR"
    );
    assert_eq!(e.cache_thumbnails(vec![("1".into(), url)], None)?, (0, 1));
    assert!(!e.root.join("thumbnails/nexus_1.png").exists());
    handle.join().unwrap()
}
