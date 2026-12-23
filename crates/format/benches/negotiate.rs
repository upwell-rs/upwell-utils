//! Benchmarks for `negotiate`: a typical browser `Accept` header, a long one and no header.

use std::hint::black_box;

use divan::Bencher;
use upwell_format::negotiate;

const OFFERS: &[&[&str]] = &[
    &["application/json"],
    &["application/yaml"],
    &["application/toml"],
    &["application/cbor"],
    &["application/msgpack", "application/x-msgpack"],
    &["application/xml", "text/xml"],
    &["application/x-www-form-urlencoded"],
];

const BROWSER: &str =
    "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8";

fn long_accept() -> String {
    let mut parts: Vec<String> = (0..60)
        .map(|index| {
            format!(
                "application/vnd.example.v{index}+json;q=0.{}",
                index % 9 + 1
            )
        })
        .collect();

    parts.push("application/cbor;q=0.95".to_owned());
    parts.push("*/*;q=0.1".to_owned());

    parts.join(", ")
}

fn offer(index: usize) -> &'static [&'static str] {
    OFFERS[index]
}

#[divan::bench]
fn browser_header(bencher: Bencher) {
    bencher.bench(|| negotiate(black_box(Some(BROWSER)), OFFERS.len(), offer));
}

#[divan::bench]
fn long_header(bencher: Bencher) {
    let accept = long_accept();

    bencher.bench(|| negotiate(black_box(Some(accept.as_str())), OFFERS.len(), offer));
}

#[divan::bench]
fn no_header(bencher: Bencher) {
    bencher.bench(|| negotiate(black_box(None), OFFERS.len(), offer));
}

fn main() {
    divan::main();
}
