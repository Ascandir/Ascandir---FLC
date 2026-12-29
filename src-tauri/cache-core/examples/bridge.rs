//! Lets the browser test in `tests/browser` use the real cache without CEF. One request per
//! connection; `599` stands for "send this to the server".
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

use flc_cache::{Body, Cache, Request};

fn main() {
    let mut args = std::env::args().skip(1);
    let cache = Cache::open(args.next().expect("cache directory"), "test-token", 1 << 34);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("{}", listener.local_addr().unwrap().port());
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut headers = HashMap::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let Some((name, value)) = line.trim_end().split_once(": ") else {
                break;
            };
            headers.insert(name.to_ascii_lowercase(), value.to_string());
        }
        let length = headers
            .get("content-length")
            .map_or(0, |n| n.parse().unwrap());
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let response = cache.handle(&Request {
            method: &headers["x-method"],
            url: &headers["x-url"],
            is_page: headers["x-page"] == "1",
            skip_cache: false,
            max_body: None,
            header: &|name| headers.get(&format!("h-{name}")).cloned(),
            body: &|| body.clone(),
        });
        cache.flush();
        let _ = match response {
            None => write!(
                stream,
                "HTTP/1.1 599 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ),
            Some(response) => {
                let mut head = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", response.status);
                if !response
                    .headers
                    .iter()
                    .any(|(name, _)| *name == "Content-Length")
                {
                    head += &format!("Content-Length: {}\r\n", response.length());
                }
                for (name, value) in &response.headers {
                    head += &format!("{name}: {value}\r\n");
                }
                write!(stream, "{head}\r\n").and_then(|()| match response.body {
                    Body::Bytes(bytes) => stream.write_all(&bytes),
                    Body::File { file, length } => {
                        std::io::copy(&mut file.take(length), &mut stream).map(|_| ())
                    }
                })
            }
        };
    }
}
