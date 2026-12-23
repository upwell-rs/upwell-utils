//! The documents the benches encode and decode.
// Each document is used by the formats behind some features only.
#![allow(dead_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A small flat-ish config: scalars first, then an array of strings.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Small {
    pub name: String,
    pub port: u16,
    pub debug: bool,
    pub ratio: f64,
    pub tags: Vec<String>,
}

/// TLS settings of the [`Server`].
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Tls {
    pub enabled: bool,
    pub cert: String,
    pub key: String,
}

/// The server table of [`Large`].
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub tls: Tls,
}

/// The rate limits table of [`Large`].
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Limits {
    pub requests: u32,
    pub burst: u32,
    pub timeout: f64,
}

/// One entry of the user list in [`Large`].
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct User {
    pub id: u32,
    pub name: String,
    pub email: String,
    pub active: bool,
    pub score: f64,
    pub roles: Vec<String>,
}

/// A large nested config: nested tables and a list of 300 users.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Large {
    pub name: String,
    pub version: u32,
    pub server: Server,
    pub limits: Limits,
    pub users: Vec<User>,
}

/// A flat document with scalar values only, which `Form` can hold.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Flat {
    pub name: String,
    pub port: u16,
    pub debug: bool,
    pub ratio: f64,
    pub user: String,
    pub page: u32,
}

/// A large flat document: 300 string entries.
pub type FlatLarge = BTreeMap<String, String>;

/// How many users and flat entries the large documents hold.
pub const USERS: u32 = 300;

/// The small document.
pub fn small() -> Small {
    Small {
        name: "upwell".to_owned(),
        port: 8080,
        debug: true,
        ratio: 0.75,
        tags: vec!["web".to_owned(), "edge".to_owned(), "beta".to_owned()],
    }
}

/// The large document.
pub fn large() -> Large {
    Large {
        name: "upwell-cluster".to_owned(),
        version: 7,
        server: Server {
            host: "0.0.0.0".to_owned(),
            port: 8443,
            tls: Tls {
                enabled: true,
                cert: "/etc/upwell/tls/cert.pem".to_owned(),
                key: "/etc/upwell/tls/key.pem".to_owned(),
            },
        },
        limits: Limits {
            requests: 1000,
            burst: 50,
            timeout: 2.5,
        },
        users: (0..USERS).map(user).collect(),
    }
}

fn user(id: u32) -> User {
    User {
        id,
        name: format!("user-{id}"),
        email: format!("user-{id}@example.com"),
        active: !id.is_multiple_of(3),
        score: f64::from(id) + 0.25,
        roles: vec!["reader".to_owned(), format!("team-{}", id % 7)],
    }
}

/// The flat document `Form` holds.
pub fn flat() -> Flat {
    Flat {
        name: "upwell".to_owned(),
        port: 8080,
        debug: true,
        ratio: 0.75,
        user: "ada lovelace".to_owned(),
        page: 3,
    }
}

/// The large flat document: 300 string entries.
pub fn flat_large() -> FlatLarge {
    (0..USERS)
        .map(|id| (format!("key-{id:03}"), format!("value {id} & more")))
        .collect()
}

/// `small()` written with JSON5-only syntax: comments, unquoted keys, single quotes, trailing
/// commas, hex and a leading plus.
pub const SMALL_JSON5: &str = "// service config\n{\n  name: 'upwell', /* the name */\n  port: 0x1F90,\n  debug: true,\n  ratio: +0.75,\n  tags: ['web', 'edge', 'beta',],\n}\n";

/// `large()` written with JSON5-only syntax.
pub fn large_json5() -> String {
    let doc = large();
    let users: String = doc
        .users
        .iter()
        .map(|user| {
            format!(
                "    {{ id: {}, name: '{}', email: '{}', active: {}, score: {}, roles: ['{}', '{}',], }},\n",
                user.id, user.name, user.email, user.active, user.score, user.roles[0], user.roles[1],
            )
        })
        .collect();

    format!(
        "// cluster config\n{{\n  name: '{}',\n  version: {},\n  /* server */\n  server: {{ host: '{}', port: {}, tls: {{ enabled: {}, cert: '{}', key: '{}', }}, }},\n  limits: {{ requests: {}, burst: {}, timeout: {}, }},\n  users: [\n{users}  ],\n}}\n",
        doc.name,
        doc.version,
        doc.server.host,
        doc.server.port,
        doc.server.tls.enabled,
        doc.server.tls.cert,
        doc.server.tls.key,
        doc.limits.requests,
        doc.limits.burst,
        doc.limits.timeout,
    )
}
