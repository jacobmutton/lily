use std::io::{stdout, Write};
use std::path::PathBuf;

use crate::cli::Cli;
use clap::Parser;

use tokio::fs::File;

use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use hyper::client::conn::http1;

use tokio::net::TcpStream;

use tokio::io::AsyncWriteExt as _;

use bytes::Bytes;
use http_body_util::{Empty, BodyExt};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

async fn post_song(url: hyper::Uri, path: PathBuf) -> Result<()> {
    let host = url.host().expect("uri has no host");
    let port = url.port_u16().unwrap_or(80);
    let addr = format!("{}:{}", host, port);
    let stream = TcpStream::connect(addr).await?;
    let io = TokioIo::new(stream);

    // Create the Hyper client
    let (mut sender, conn) = http1::handshake(io).await?;

    // Spawn a task to poll the connection, driving the HTTP state
    tokio::task::spawn(async move {
        if let Err(err) = conn.await {
            println!("Connection failed: {:?}", err);
        }
    });

    // The authority of our URL will be the hostname of the httpbin remote
    let authority = url.authority().unwrap().clone();

    let request_path: String = String::from(path.to_str().unwrap());

    // Create an HTTP request with an empty body and a HOST header
    let req = Request::builder()
        .method(Method::POST)
        .uri(url)
        .header(hyper::header::HOST, authority.as_str())
        .body(String::from(request_path))?;


    // Await the response...
    let mut res = sender.send_request(req).await?;

    let mut buffer = File::create("buffer.m4a").await?;

    println!("Response status: {}", res.status());

    // Stream the body, writing each frame to stdout as it arrives
    while let Some(next) = res.frame().await {
        let frame = next?;
        if let Some(chunk) = frame.data_ref() {
            buffer.write_all(chunk).await?;
        }
    }

    Ok(())
}

async fn fetch_url(url: hyper::Uri) -> Result<()> {
    let host = url.host().expect("uri has no host");
    let port = url.port_u16().unwrap_or(80);
    let addr = format!("{}:{}", host, port);
    let stream = TcpStream::connect(addr).await?;
    let io = TokioIo::new(stream);

    // Create the Hyper client
    let (mut sender, conn) = http1::handshake(io).await?;

    // Spawn a task to poll the connection, driving the HTTP state
    tokio::task::spawn(async move {
        if let Err(err) = conn.await {
            println!("Connection failed: {:?}", err);
        }
    });

    // The authority of our URL will be the hostname of the httpbin remote
    let authority = url.authority().unwrap().clone();

    // Create an HTTP request with an empty body and a HOST header
    let req = Request::builder()
        .uri(url)
        .header(hyper::header::HOST, authority.as_str())
        .body(Empty::<Bytes>::new())?;

    // Await the response...
    let mut res = sender.send_request(req).await?;

    println!("Response status: {}", res.status());

    // Stream the body, writing each frame to stdout as it arrives
    while let Some(next) = res.frame().await {
        let frame = next?;
        if let Some(chunk) = frame.data_ref() {
            stdout().write_all(chunk)?;
        }
    }

    Ok(())
}

#[tokio::main]
pub async fn start_client() -> Result<()> {
    let args = Cli::parse();
    let path = args.path;

    if path == PathBuf::from("./songs") {
        let url: hyper::Uri = "http://localhost:3000/songs".parse::<hyper::Uri>().unwrap();
        fetch_url(url).await
    } else {
        let url: hyper::Uri = "http://localhost:3000".parse::<hyper::Uri>().unwrap();
        post_song(url, path).await
    }

}

