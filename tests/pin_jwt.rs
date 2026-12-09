//! Pins: `p6m jwt` and `p6m jwt insecure`. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use base64::Engine;
use common::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let inner = Sha256::new()
        .chain_update(&ipad)
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(&opad)
        .chain_update(inner)
        .finalize()
        .to_vec()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn parts(token: &str) -> (Value, Value, String) {
    let p: Vec<&str> = token.split('.').collect();
    assert_eq!(p.len(), 3, "three dot-separated parts: {token}");
    let h = serde_json::from_slice(&B64.decode(p[0]).unwrap()).unwrap();
    let c = serde_json::from_slice(&B64.decode(p[1]).unwrap()).unwrap();
    (h, c, p[2].to_string())
}

#[test]
fn pin_jwt_insecure_prints_token_without_newline() {
    let s = Sandbox::new();
    let r = s.run(&["jwt", "insecure"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.stderr, "");
    assert!(!r.stdout.ends_with('\n'), "no trailing newline");
    assert_eq!(r.stdout.split('.').count(), 3);
}

#[test]
fn pin_jwt_insecure_header_and_fixed_claims() {
    let s = Sandbox::new();
    let r = s.run(&["jwt", "insecure"]);
    let (h, mut c, _) = parts(&r.stdout);
    assert_eq!(h, json!({"alg": "HS256", "typ": "JWT"}));
    c.as_object_mut().unwrap().remove("exp");
    assert_eq!(
        c,
        json!({
            "iss": "http://example.com",
            "sub": "1234567890",
            "name": "John Doe",
            "admin": true,
            "scope": "products:read products:write orders:read",
        })
    );
}

#[test]
fn pin_jwt_insecure_signed_hs256_with_key_insecure() {
    let s = Sandbox::new();
    let r = s.run(&["jwt", "insecure"]);
    let (_, _, sig) = parts(&r.stdout);
    let signing_input = r.stdout.rsplitn(2, '.').nth(1).unwrap();
    assert_eq!(
        sig,
        B64.encode(hmac_sha256(b"insecure", signing_input.as_bytes()))
    );
}

#[test]
fn pin_jwt_insecure_expire_days_and_aliases() {
    let s = Sandbox::new();
    for args in [
        &["jwt", "insecure", "--expire-days", "7"][..],
        &["jwt", "insecure", "--expire", "7"],
        &["jwt", "insecure", "-e", "7"],
        &["jwt", "u", "-e", "7"],
    ] {
        let before = now();
        let r = s.run(args);
        let after = now();
        assert_eq!(r.code, Some(0), "{args:?}");
        let exp = parts(&r.stdout).1["exp"].as_i64().unwrap();
        assert!(
            exp >= before + 7 * 86400 && exp <= after + 7 * 86400,
            "{args:?}: exp {exp}"
        );
    }
}

#[test]
fn pin_jwt_insecure_expire_days_accepts_one_rejects_zero() {
    // The parser accepts 1 and refuses 0. (Its help said "greater than 1" before the fixes.)
    let s = Sandbox::new();
    assert_eq!(s.run(&["jwt", "insecure", "-e", "1"]).code, Some(0));
    pin_run("jwt_expire_zero", &s.run(&["jwt", "insecure", "-e", "0"]));
}
