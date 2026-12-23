use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
};

fn mock(status: u16, answer: &str, delay: u64, timeout_ms: u64) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let settings = Settings {
        enabled: true,
        base_url: format!("http://{}/v1", listener.local_addr().unwrap()),
        timeout_ms,
        ..Default::default()
    };
    let body = serde_json::json!({"choices":[{"message":{"content":answer}}]}).to_string();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 4096];
        let _ = stream.read(&mut buf);
        std::thread::sleep(Duration::from_millis(delay));
        let _ = write!(
            stream,
            "HTTP/1.1 {status} Response\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    });
    run("ក្មេងtest".into(), settings, || {})
}

#[test]
fn bilingual_http_fallback() {
    assert_eq!(mock(200, "ក្មេងTest!", 0, 1500), "ក្មេង Test!");
    assert_eq!(mock(500, "wrong", 0, 1500), "ក្មេង test");
    assert_eq!(mock(200, "  ", 0, 1500), "ក្មេង test");
    let start = Instant::now();
    assert_eq!(mock(200, "late", 800, 60), "ក្មេង test");
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn restores_english_terms_even_with_labs_off() {
    let text = "បងថាម៉ៃក្រូហ្វូននិងអាសេស៊ីប៊ីលីធី";
    assert_eq!(
        finish_with_context(text.into(), "km", None, || {}),
        "បងថា microphone និង accessibility"
    );
}

#[test]
fn bilingual_defaults_and_privacy() {
    let mut s = Settings::default();
    assert!(!s.enabled && !s.cloud);
    assert_eq!(s.timeout_ms, 2500);
    assert_eq!(run("ក្មេងtest".into(), s.clone(), || panic!()), "ក្មេង test");
    assert_eq!(finish("A  B".into(), "en", || panic!()), "A  B");
    s.base_url = "https://example.com/v1".into();
    assert!(s.endpoint().is_none());
    s.cloud_base_url = s.base_url.clone();
    s.cloud = true;
    assert!(s.endpoint().is_some());
    s.cloud_base_url = "http://example.com".into();
    assert!(s.endpoint().is_none());
}
