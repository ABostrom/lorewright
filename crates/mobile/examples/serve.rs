//! The phone app in a browser on this computer, for working on its screens:
//!
//! `cargo run -p lorewright-mobile --example serve -- <folder to keep the vault in>`
//!
//! then open http://127.0.0.1:4177 (in the browser's phone view).

use std::path::Path;
use std::sync::Arc;

use lorewright_mobile::{GitHub, Phone};
use tiny_http::{Header, Response, Server};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("say which folder to keep the vault in");
    let phone = Arc::new(Phone::new(dir, GitHub::default()));
    let server = Arc::new(Server::http("127.0.0.1:4177").expect("port 4177 is free"));
    println!("http://127.0.0.1:4177");
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let (phone, server) = (phone.clone(), server.clone());
            std::thread::spawn(move || {
                while let Ok(mut req) = server.recv() {
                    let mut body = String::new();
                    let _ = req.as_reader().read_to_string(&mut body);
                    let (code, kind, bytes) = answer(&phone, req.url(), &body);
                    let kind = Header::from_bytes("Content-Type", kind).unwrap();
                    let _ = req.respond(
                        Response::from_data(bytes)
                            .with_status_code(code)
                            .with_header(kind),
                    );
                }
            })
        })
        .collect();
    for t in threads {
        let _ = t.join();
    }
}

fn answer(phone: &Phone, url: &str, body: &str) -> (u16, &'static str, Vec<u8>) {
    let args: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let json = "application/json";
    match url {
        "/call" => match phone.call(args["name"].as_str().unwrap_or(""), &args["args"]) {
            Ok(v) => (200, json, v.to_string().into_bytes()),
            Err(e) => (400, "text/plain; charset=utf-8", e.into_bytes()),
        },
        "/image" => match phone.image(args["name"].as_str().unwrap_or("")) {
            Ok(b) => (200, "application/octet-stream", b),
            Err(e) => (400, "text/plain; charset=utf-8", e.into_bytes()),
        },
        _ => {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let (file, kind) = match url {
                "/" => ("mobile/ui/index.html", "text/html; charset=utf-8"),
                "/app.js" => ("mobile/ui/app.js", "text/javascript; charset=utf-8"),
                "/style.css" => ("mobile/ui/style.css", "text/css; charset=utf-8"),
                "/fonts/Inter.ttf" => ("assets/fonts/Inter.ttf", "font/ttf"),
                "/fonts/Cinzel.ttf" => ("assets/fonts/Cinzel.ttf", "font/ttf"),
                _ => return (404, "text/plain", Vec::new()),
            };
            (200, kind, std::fs::read(repo.join(file)).unwrap_or_default())
        }
    }
}
