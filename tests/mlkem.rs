//! Conformance tests for the vendored ML-KEM (FIPS 203).
//!
//! `tests/data/mlkem_kat.txt` holds known-answer tests converted from NIST's
//! ACVP vectors (usnistgov/ACVP-Server, ML-KEM-keyGen-FIPS203 and
//! ML-KEM-encapDecap-FIPS203): key generation from seeds, encapsulation with
//! fixed randomness, decapsulation of valid AND modified ciphertexts (the
//! implicit-rejection path), and the two key checks. Agreeing with itself
//! proves nothing; these prove the code agrees with the standard.
//!
//! The committed file is a subset covering all three parameter sets. Set
//! FLOWLANG_MLKEM_KAT to a file in the same format to run more (the full
//! ACVP set is 240 cases).

use flowlang::mlkem::{
    check_dk, check_ek, decaps, encaps, encaps_derand, keygen, keygen_derand, Params, MLKEM1024, MLKEM512, MLKEM768,
};

fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0, "odd hex length");
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn arr32(s: &str) -> [u8; 32] {
    let v = unhex(s);
    let mut a = [0u8; 32];
    a.copy_from_slice(&v);
    a
}

fn params(name: &str) -> Params {
    match name {
        "512" => MLKEM512,
        "768" => MLKEM768,
        "1024" => MLKEM1024,
        other => panic!("unknown parameter set {}", other),
    }
}

/// Runs every case in a KAT file; returns how many of each kind ran.
fn run_kat(text: &str) -> [usize; 5] {
    let mut counts = [0usize; 5];
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let f: Vec<&str> = line.split_whitespace().collect();
        let p = params(f[1]);
        let at = format!("line {} ({} {})", n + 1, f[0], f[1]);
        match f[0] {
            "keygen" => {
                let (ek, dk) = keygen_derand(&p, &arr32(f[2]), &arr32(f[3]));
                assert_eq!(ek, unhex(f[4]), "ek, {}", at);
                assert_eq!(dk, unhex(f[5]), "dk, {}", at);
                counts[0] += 1;
            }
            "encap" => {
                let (c, k) = encaps_derand(&p, &unhex(f[2]), &arr32(f[3])).unwrap();
                assert_eq!(c, unhex(f[4]), "ciphertext, {}", at);
                assert_eq!(k.to_vec(), unhex(f[5]), "shared secret, {}", at);
                counts[1] += 1;
            }
            "decap" => {
                let k = decaps(&p, &unhex(f[2]), &unhex(f[3])).unwrap();
                assert_eq!(k.to_vec(), unhex(f[4]), "shared secret, {}", at);
                counts[2] += 1;
            }
            "dkcheck" => {
                assert_eq!(check_dk(&p, &unhex(f[2])), f[3] == "1", "{}", at);
                counts[3] += 1;
            }
            "ekcheck" => {
                assert_eq!(check_ek(&p, &unhex(f[2])), f[3] == "1", "{}", at);
                counts[4] += 1;
            }
            other => panic!("unknown case kind {} at line {}", other, n + 1),
        }
    }
    counts
}

#[test]
fn nist_acvp_known_answers() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/mlkem_kat.txt")).unwrap();
    let c = run_kat(&text);
    println!("committed KAT: keygen {} encap {} decap {} dkcheck {} ekcheck {}", c[0], c[1], c[2], c[3], c[4]);
    assert!(c.iter().all(|&n| n >= 6), "KAT file is missing a case kind: {:?}", c);
}

#[test]
fn nist_acvp_known_answers_external() {
    let path = match std::env::var("FLOWLANG_MLKEM_KAT") {
        Ok(p) if !p.is_empty() => p,
        _ => return,
    };
    let c = run_kat(&std::fs::read_to_string(&path).unwrap());
    println!("external KAT {}: keygen {} encap {} decap {} dkcheck {} ekcheck {}", path, c[0], c[1], c[2], c[3], c[4]);
    assert!(c.iter().sum::<usize>() > 0);
}

#[test]
fn sizes_match_fips203_table_3() {
    for (p, ek, dk, ct) in [(MLKEM512, 800, 1632, 768), (MLKEM768, 1184, 2400, 1088), (MLKEM1024, 1568, 3168, 1568)] {
        assert_eq!((p.ek_len(), p.dk_len(), p.ct_len()), (ek, dk, ct));
        let (e, d) = keygen(&p);
        let (c, _) = encaps(&p, &e).unwrap();
        assert_eq!((e.len(), d.len(), c.len()), (ek, dk, ct));
    }
}

#[test]
fn random_round_trips() {
    for p in [MLKEM512, MLKEM768, MLKEM1024] {
        for _ in 0..20 {
            let (ek, dk) = keygen(&p);
            assert!(check_ek(&p, &ek) && check_dk(&p, &dk));
            let (ct, a) = encaps(&p, &ek).unwrap();
            let b = decaps(&p, &dk, &ct).unwrap();
            assert_eq!(a, b);
            // fresh randomness every time
            let (ct2, a2) = encaps(&p, &ek).unwrap();
            assert_ne!(ct, ct2);
            assert_ne!(a, a2);
        }
    }
}

/// A tampered ciphertext decapsulates without error to a different secret,
/// and the same tampered ciphertext always gives the same one.
#[test]
fn tampered_ciphertext_is_implicitly_rejected() {
    for p in [MLKEM512, MLKEM768, MLKEM1024] {
        let (ek, dk) = keygen(&p);
        let (ct, good) = encaps(&p, &ek).unwrap();
        for pos in [0, ct.len() / 2, ct.len() - 1] {
            let mut bad = ct.clone();
            bad[pos] ^= 0x01;
            let k1 = decaps(&p, &dk, &bad).unwrap();
            let k2 = decaps(&p, &dk, &bad).unwrap();
            assert_ne!(k1, good);
            assert_eq!(k1, k2);
        }
        // someone else's key pair does not recover the secret either
        let (_, other_dk) = keygen(&p);
        assert_ne!(decaps(&p, &other_dk, &ct).unwrap(), good);
    }
}

#[test]
fn malformed_inputs_are_errors_not_panics() {
    let p = MLKEM768;
    let (ek, dk) = keygen(&p);
    let (ct, _) = encaps(&p, &ek).unwrap();
    assert!(encaps(&p, &ek[..ek.len() - 1]).is_err());
    assert!(encaps(&p, &[]).is_err());
    assert!(encaps(&MLKEM1024, &ek).is_err());
    // a coefficient of 0xfff is >= q: fails the modulus check
    let mut big = ek.clone();
    big[0] = 0xff;
    big[1] |= 0x0f;
    assert!(encaps(&p, &big).is_err());
    assert!(decaps(&p, &dk, &ct[..ct.len() - 1]).is_err());
    assert!(decaps(&p, &dk, &[]).is_err());
    assert!(decaps(&p, &dk[..dk.len() - 1], &ct).is_err());
    assert!(decaps(&MLKEM512, &dk, &ct).is_err());
    // corrupting the embedded public key breaks the stored hash
    let mut bad_dk = dk.clone();
    bad_dk[384 * p.k + 5] ^= 0x10;
    assert!(decaps(&p, &bad_dk, &ct).is_err());
}
