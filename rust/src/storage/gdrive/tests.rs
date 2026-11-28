use super::*;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
};
#[derive(Default)]
struct State {
    files: BTreeMap<String, (String, Vec<u8>, bool)>,
    next: usize,
    lost_ack: bool,
    queries: usize,
    refreshes: usize,
}
#[test]
fn native_drive_resumes_lost_ack_and_verifies_key_publication() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(State::default()));
    let shared = state.clone();
    let endpoint = origin.clone();
    let server = thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap();
            let target = parts.next().unwrap();
            if target == "/stop" {
                break;
            }
            let mut headers = BTreeMap::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                let (k, v) = line.split_once(':').unwrap();
                headers.insert(k.to_lowercase(), v.trim().to_owned());
            }
            let mut body = vec![
                0;
                headers
                    .get("content-length")
                    .map_or(0, |s| s.parse::<usize>().unwrap())
            ];
            reader.read_exact(&mut body).unwrap();
            let url = reqwest::Url::parse(&format!("{endpoint}{target}")).unwrap();
            let path = url.path();
            let query = url.query_pairs().collect::<BTreeMap<_, _>>();
            let mut state = shared.lock().unwrap();
            let mut code = 200;
            let mut extra = String::new();
            let mut data = Vec::new();
            if path == "/oauth" {
                state.refreshes += 1;
                assert!(String::from_utf8_lossy(&body).contains("refresh_token=refresh"));
                data = serde_json::to_vec(&json!({"access_token":"refreshed","expires_in":3600}))
                    .unwrap();
            } else {
                assert_eq!(headers.get("authorization").unwrap(), "Bearer refreshed");
                if path == "/api/files/folder" {
                    data=serde_json::to_vec(&json!({"id":"folder","mimeType":"application/vnd.google-apps.folder","capabilities":{"canAddChildren":true}})).unwrap();
                } else if path == "/api/files/generateIds" {
                    state.next += 1;
                    data =
                        serde_json::to_vec(&json!({"ids":[format!("id{}",state.next)]})).unwrap();
                } else if path == "/api/files" {
                    let q = query.get("q").unwrap();
                    let entries = state
                        .files
                        .iter()
                        .filter(|(_, (_, _, visible))| *visible)
                        .filter(|(_, (key, _, _))| {
                            !q.contains("key='key'") || q.contains(&format!("value='{key}'"))
                        })
                        .map(|(id, (key, _, _))| json!({"id":id,"appProperties":{"key":key}}))
                        .collect::<Vec<_>>();
                    data = serde_json::to_vec(&json!({"files":entries})).unwrap();
                } else if path == "/upload/files" {
                    let metadata: Value = serde_json::from_slice(&body).unwrap();
                    let id = metadata["id"].as_str().unwrap();
                    assert_eq!(metadata["appProperties"]["workflow"], "staging-v1");
                    state.files.insert(
                        id.into(),
                        (
                            metadata["appProperties"]["key"].as_str().unwrap().into(),
                            Vec::new(),
                            false,
                        ),
                    );
                    extra = format!("Location: {endpoint}/session/{id}\r\n");
                } else if let Some(id) = path.strip_prefix("/session/") {
                    let range = &headers["content-range"];
                    if range.starts_with("bytes */") {
                        state.queries += 1;
                        let n = state.files[id].1.len();
                        code = 308;
                        extra = format!("Range: bytes=0-{}\r\n", n - 1);
                    } else {
                        let end = range
                            .split('/')
                            .next()
                            .unwrap()
                            .split('-')
                            .next_back()
                            .unwrap()
                            .parse::<usize>()
                            .unwrap()
                            + 1;
                        let total = range
                            .split('/')
                            .next_back()
                            .unwrap()
                            .parse::<usize>()
                            .unwrap();
                        let file = &mut state.files.get_mut(id).unwrap().1;
                        file.extend_from_slice(&body);
                        assert_eq!(file.len(), end);
                        if !state.lost_ack {
                            state.lost_ack = true;
                            code = 503;
                        } else if end < total {
                            code = 308;
                            extra = format!("Range: bytes=0-{}\r\n", end - 1);
                        }
                    }
                } else if let Some(id) = path.strip_prefix("/api/files/") {
                    match method {
                        "PATCH" => {
                            state.files.get_mut(id).unwrap().2 = true;
                        }
                        "DELETE" => {
                            state.files.remove(id);
                            code = 204;
                        }
                        "GET" => {
                            data = state.files[id].1.clone();
                        }
                        _ => panic!("unexpected method"),
                    }
                } else {
                    panic!("unexpected {method} {target}");
                }
            }
            write!(stream,"HTTP/1.1 {code} test\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n{extra}\r\n",data.len()).unwrap();
            stream.write_all(&data).unwrap();
        }
    });
    let root = std::env::temp_dir().join(format!("wf-drive-{}", crate::storage::run_id()));
    std::fs::create_dir(&root).unwrap();
    let profile = root.join("oauth.json");
    std::fs::write(
        &profile,
        r#"{"refresh_token":"refresh","client_id":"client","client_secret":"secret"}"#,
    )
    .unwrap();
    let drive = Drive::at(
        "folder",
        &profile,
        &format!("{origin}/api"),
        &format!("{origin}/upload"),
        &format!("{origin}/oauth"),
    )
    .unwrap();
    let bytes = vec![73u8; 9 * 1024 * 1024 + 37];
    drive
        .write_stream(
            "objects/example",
            Box::new(io::Cursor::new(bytes.clone())),
            bytes.len() as u64,
            true,
        )
        .unwrap();
    let mut read = Vec::new();
    drive
        .read("objects/example")
        .unwrap()
        .read_to_end(&mut read)
        .unwrap();
    assert_eq!(read, bytes);
    assert_eq!(drive.list("objects/").unwrap(), vec!["objects/example"]);
    assert_eq!(
        drive
            .write_stream(
                "objects/example",
                Box::new(io::Cursor::new(Vec::new())),
                0,
                true
            )
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    {
        let state = state.lock().unwrap();
        assert_eq!(state.queries, 1);
        assert_eq!(state.refreshes, 1);
    }
    drive.remove("objects/example").unwrap();
    assert!(drive.list("").unwrap().is_empty());
    let _ = reqwest::blocking::get(format!("{origin}/stop"));
    server.join().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
