//! `/api/access` through a real listener.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};

use govee_toolkit_server::{Options, Web, serve};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn lan_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

struct Answer {
    status: u16,
    head: String,
    body: Value,
}

async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: &str,
) -> Answer {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let cookie = cookie
        .map(|c| format!("Cookie: {c}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n{cookie}\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    Answer {
        status: head[9..12].parse().unwrap(),
        head: head.to_owned(),
        body: serde_json::from_str(body).unwrap_or(Value::Null),
    }
}

fn cookie_of(head: &str) -> String {
    head.lines()
        .find_map(|line| line.strip_prefix("set-cookie: "))
        .and_then(|value| value.split(';').next())
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn a_client_on_the_network_gives_the_code_once() {
    let Some(ip) = lan_ip() else { return };
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = Options {
        web: Web::None,
        ..Options::default()
    };
    tokio::spawn(async move { serve(listener, &options).await });
    let here = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port);
    let lan = SocketAddr::new(ip, port);

    assert_eq!(
        http(lan, "GET", "/api/settings", None, "").await.status,
        200
    );
    let set = http(here, "PUT", "/api/access", None, r#"{"code":"123456"}"#).await;
    assert_eq!(set.status, 200);

    assert_eq!(
        http(here, "GET", "/api/settings", None, "").await.status,
        200
    );
    let refused = http(lan, "GET", "/api/settings", None, "").await;
    assert_eq!(refused.status, 401);
    assert_eq!(refused.body["code"], "access_code");
    let state = http(lan, "GET", "/api/access", None, "").await;
    assert_eq!(state.body["set"], true);
    assert_eq!(state.body["granted"], false);
    let removed = http(lan, "PUT", "/api/access", None, r#"{"code":null}"#).await;
    assert_eq!(removed.status, 401);
    assert_eq!(removed.body["code"], "access_code");

    let wrong = http(
        lan,
        "POST",
        "/api/access/login",
        None,
        r#"{"code":"654321"}"#,
    )
    .await;
    assert_eq!(wrong.body["code"], "access_wrong");
    let right = http(
        lan,
        "POST",
        "/api/access/login",
        None,
        r#"{"code":"123456"}"#,
    )
    .await;
    assert_eq!(right.status, 200);
    let cookie = cookie_of(&right.head);
    assert_eq!(
        http(lan, "GET", "/api/settings", Some(&cookie), "")
            .await
            .status,
        200
    );

    let changed = http(
        lan,
        "PUT",
        "/api/access",
        Some(&cookie),
        r#"{"code":"777777"}"#,
    )
    .await;
    assert_eq!(changed.status, 200);
    assert_eq!(
        http(lan, "GET", "/api/settings", Some(&cookie), "")
            .await
            .status,
        401
    );
    let fresh = cookie_of(&changed.head);
    assert_eq!(
        http(lan, "GET", "/api/settings", Some(&fresh), "")
            .await
            .status,
        200
    );
}
