use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use crate::heap_buffer::get_char_buffer;

pub async fn run_sitemap_server(addr: &str) {
    let listener = TcpListener::bind(addr).await.unwrap_or_else(|e| {
        panic!("Failed to bind {}: {}", addr, e);
    });
    println!("Sitemap server listening on http://{}", addr);
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(async move {
                    handle_connection(stream).await;
                });
            }
            Err(e) => {
                eprintln!("Connection failed: {}", e);
            }
        }
    }
}

async fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0u8; 0x400];
    let n = stream.read(&mut buffer).await.unwrap_or(0);
    let request = String::from_utf8_lossy(&buffer[..n]);
    let first_line = request.lines().next().unwrap_or_default();
    let path = if let Some(pos1) = first_line.find(' ') {
        if let Some(pos2) = first_line[pos1 + 1..].find(' ') {
            &first_line[pos1 + 1..pos1 + 1 + pos2]
        } else {
            "/"
        }
    } else {
        "/"
    };
    if path == "/" || path == "/sitemap.xml" {
        let body = get_char_buffer();
        let header = format!(
            "HTTP/1.1 200 OK\r\n\
Content-Type: application/xml; charset=utf-8\r\n\
Content-Length: {}\r\n\
Connection: close\r\n\r\n",
body.as_bytes().len()
        );
        let _ = stream.write_all(header.as_bytes()).await;
        let _ = stream.write_all(body.as_bytes()).await;
    } else {
        let body = b"404 Not Found";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\n\
Content-Type: text/plain\r\n\
Content-Length: {}\r\n\
Connection: close\r\n\r\n",
body.len()
        );
        let _ = stream.write_all(header.as_bytes()).await;
        let _ = stream.write_all(body).await;
    }
    let _ = stream.flush().await;
}
