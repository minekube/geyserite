//! Reads some files of a zip on a web server without downloading the rest
//!
//! No Java counterpart: Java downloads the whole client of Minecraft, 43 MB, for 130 KB of it, and keeps
//! a list of its 35,000 files while it reads them.

use std::io::Read;

use anyhow::{bail, ensure, Context};
use bytes::{Buf, Bytes, BytesMut};
use flate2::read::DeflateDecoder;
use flate2::Crc;
use futures::future::try_join_all;
use reqwest::header::RANGE;
use reqwest::{Client, Response, StatusCode};

use super::web_utils::get_client;

/// The last record, which tells where the directory is. A comment of up to 64 KB can follow it.
const END: &[u8] = b"PK\x05\x06";
const END_LENGTH: usize = 22;
const LONGEST_COMMENT: usize = u16::MAX as usize;
/// A file in the directory
const FILE: &[u8] = b"PK\x01\x02";
const FILE_LENGTH: usize = 46;
/// A file in front of its content
const CONTENT: &[u8] = b"PK\x03\x04";
const CONTENT_LENGTH: u64 = 30;

/// Where a file is in the zip
#[derive(Debug, Clone, Copy)]
struct ZipFile {
    offset: u64,
    method: u16,
    checksum: u32,
    compressed: u64,
    size: u64,
}

/// The contents of these files, in the same order
pub async fn read_files(url: &str, names: &[&str]) -> anyhow::Result<Vec<Vec<u8>>> {
    let client = get_client();
    let files = find(&client, url, names).await?;
    let files = names.iter().zip(files).map(|(name, file)| {
        let client = &client;
        async move {
            let file = file.with_context(|| format!("{url} has no {name}"))?;
            read(client, url, file).await.with_context(|| format!("{name} of {url}"))
        }
    });
    try_join_all(files).await
}

/// Asks for a part, such as `5-9` or `-5` for the last 5 bytes
async fn part(client: &Client, url: &str, range: String) -> anyhow::Result<Response> {
    let request = client.get(url).header(RANGE, format!("bytes={range}"));
    let response = request.send().await?.error_for_status()?;
    // Mojang's server can do it. All 43 MB for each part would be worse than to try again at the next start.
    ensure!(
        response.status() == StatusCode::PARTIAL_CONTENT,
        "{url} can't be downloaded in parts, maybe because of a proxy that drops the Range header ({})",
        response.status()
    );
    Ok(response)
}

/// Looks for these files in the directory. It is large, so nothing else of it is kept.
async fn find(client: &Client, url: &str, names: &[&str]) -> anyhow::Result<Vec<Option<ZipFile>>> {
    let end = part(client, url, format!("-{}", END_LENGTH + LONGEST_COMMENT)).await?.bytes().await?;
    let start = end.windows(END_LENGTH).rposition(|record| record.starts_with(END));
    let mut record = &end[start.with_context(|| format!("{url} is no zip"))? + 12..];
    let (length, offset) = (u64::from(record.get_u32_le()), u64::from(record.get_u32_le()));
    let mut found = vec![None; names.len()];
    if length == 0 {
        return Ok(found);
    }

    let mut directory = part(client, url, format!("{offset}-{}", offset + length - 1)).await?;
    let mut unread = BytesMut::new();
    while let Some(bytes) = directory.chunk().await? {
        unread.extend_from_slice(&bytes);
        while let Some((name, file)) = next_file(&mut unread)? {
            if let Some(index) = names.iter().position(|wanted| wanted.as_bytes() == name) {
                found[index] = Some(file);
            }
        }
    }
    ensure!(unread.is_empty(), "The directory of {url} ends too early");
    Ok(found)
}

/// Takes a file from the directory. `None` if not all of it is there yet.
fn next_file(unread: &mut BytesMut) -> anyhow::Result<Option<(Bytes, ZipFile)>> {
    if unread.len() < FILE_LENGTH {
        return Ok(None);
    }
    ensure!(unread.starts_with(FILE), "The directory of the zip is damaged");
    let number = |at: usize| u32::from_le_bytes([unread[at], unread[at + 1], unread[at + 2], unread[at + 3]]);
    let short = |at: usize| u16::from_le_bytes([unread[at], unread[at + 1]]);
    let name_length = usize::from(short(28));
    let length = FILE_LENGTH + name_length + usize::from(short(30)) + usize::from(short(32));
    if unread.len() < length {
        return Ok(None);
    }
    let file = ZipFile {
        offset: number(42).into(),
        method: short(10),
        checksum: number(16),
        compressed: number(20).into(),
        size: number(24).into(),
    };
    let name = unread.split_to(length).freeze().slice(FILE_LENGTH..FILE_LENGTH + name_length);
    Ok(Some((name, file)))
}

async fn read(client: &Client, url: &str, file: ZipFile) -> anyhow::Result<Vec<u8>> {
    let range = format!("{}-{}", file.offset, file.offset + CONTENT_LENGTH - 1);
    let head = part(client, url, range).await?.bytes().await?;
    ensure!(head.starts_with(CONTENT) && head.len() as u64 == CONTENT_LENGTH, "There is no file");
    // The name and more about the file are between
    let mut lengths = &head[26..];
    let between = u64::from(lengths.get_u16_le()) + u64::from(lengths.get_u16_le());
    let start = file.offset + CONTENT_LENGTH + between;
    let bytes = if file.compressed == 0 {
        Bytes::new()
    } else {
        part(client, url, format!("{start}-{}", start + file.compressed - 1)).await?.bytes().await?
    };

    let content = match file.method {
        0 => bytes.to_vec(),
        8 => {
            let mut content = Vec::with_capacity(file.size as usize);
            // One byte more tells that it is too long
            DeflateDecoder::new(&*bytes).take(file.size + 1).read_to_end(&mut content)?;
            content
        }
        method => bail!("Compressed in an unknown way: {method}"),
    };
    let mut checksum = Crc::new();
    checksum.update(&content);
    ensure!(content.len() as u64 == file.size && checksum.sum() == file.checksum, "It is damaged");
    Ok(content)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use zip::write::{ExtendedFileOptions, FileOptions};
    use zip::{CompressionMethod, ZipWriter};

    use super::*;

    /// A server that has the content, and sends parts of it if `has_parts`. Returns its URL.
    async fn serve(content: Vec<u8>, has_parts: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    assert_ne!(stream.read_buf(&mut request).await.unwrap(), 0);
                }
                let request = String::from_utf8(request).unwrap().to_lowercase();
                let range = request.lines().find_map(|line| line.strip_prefix("range: bytes=")).unwrap();
                let part = match range.split_once('-').unwrap() {
                    ("", last) => &content[content.len().saturating_sub(last.parse().unwrap())..],
                    (first, last) => &content[first.parse().unwrap()..=last.parse().unwrap()],
                };
                let (status, body) = if has_parts { ("206 Partial Content", part) } else { ("200 OK", &*content) };
                let head = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).await.unwrap();
                // Who gets everything instead of a part doesn't read it
                let _ = stream.write_all(body).await;
            }
        });
        url
    }

    fn zip() -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, method, content: &[u8]| {
            let mut options = FileOptions::<ExtendedFileOptions>::default().compression_method(method);
            // More between the name and the content
            options.add_extra_data(0x4242, vec![1; 9].into_boxed_slice(), false).unwrap();
            zip.start_file(name, options).unwrap();
            zip.write_all(content).unwrap();
        };
        add("stored", CompressionMethod::Stored, b"as it is");
        for index in 0..5000 {
            add(&format!("folder/unused {index}"), CompressionMethod::Deflated, &[index as u8; 100]);
        }
        add("large", CompressionMethod::Deflated, &[7; 300_000]);
        add("empty", CompressionMethod::Stored, b"");
        zip.set_comment("PK at the end");
        zip.finish().unwrap().into_inner()
    }

    #[tokio::test]
    async fn only_the_wanted_files_are_read() {
        let url = serve(zip(), true).await;
        let files = read_files(&url, &["large", "stored", "empty", "folder/unused 4999"]).await.unwrap();
        assert_eq!(files, [vec![7; 300_000], b"as it is".to_vec(), Vec::new(), vec![4999u16 as u8; 100]]);

        let error = read_files(&url, &["stored", "missing"]).await.unwrap_err();
        assert!(error.to_string().ends_with("has no missing"), "{error}");
    }

    #[tokio::test]
    async fn whatever_is_not_the_zip_is_refused() {
        let error = |content, has_parts| async move {
            let url = serve(content, has_parts).await;
            format!("{:#}", read_files(&url, &["stored"]).await.unwrap_err())
        };
        assert!(error(zip(), false).await.contains("in parts"));
        assert!(error(b"<html>".to_vec(), true).await.contains("is no zip"));

        let mut damaged = zip();
        let content = damaged.windows(8).position(|part| part == b"as it is").unwrap();
        damaged[content] ^= 1;
        assert!(error(damaged, true).await.contains("damaged"));
    }
}
