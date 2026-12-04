//! Vendored ML-KEM (FIPS 203, the standardized CRYSTALS-Kyber), the
//! post-quantum key-encapsulation mechanism, dependency-free. All three
//! parameter sets are supported: ML-KEM-512, ML-KEM-768 and ML-KEM-1024.
//!
//! A KEM replaces a Diffie-Hellman exchange like this: one side generates a
//! key pair and sends the encapsulation key `ek`; the other side calls
//! `encaps(ek)` and gets a ciphertext to send back plus a 32-byte shared
//! secret; the first side calls `decaps(dk, ct)` and gets the same secret.
//! Use the secret as input to a KDF, together with any classical (X25519)
//! secret when running hybrid, never directly as a cipher key.
//!
//! Implementation notes:
//! * Arithmetic on secret values is branch-free and division-free. Reduction
//!   mod q and the rounding in Compress use a multiply-shift with a fixed
//!   correction step, never `/` or `%` on a secret (the "KyberSlash" leak).
//! * `decaps` re-encrypts and compares in constant time, and on mismatch
//!   returns the implicit-rejection secret of FIPS 203 rather than an error,
//!   so a tampered ciphertext is indistinguishable from a valid one here; it
//!   simply yields a secret the sender does not have.
//! * `encaps` checks the encapsulation key (length and modulus check) and
//!   `decaps` checks the decapsulation key (length and hash check) and the
//!   ciphertext length, as FIPS 203 section 7 requires.
//! * Randomness comes from `rand::secure_bytes` (the OS CSPRNG, fail-closed).
//! * Secret intermediates are not zeroized on drop.
//!
//! Verified against NIST's ACVP vectors for FIPS 203 (key generation,
//! encapsulation, decapsulation including modified ciphertexts, and both
//! key checks) in `tests/mlkem.rs`.
//!
//! ```
//! use flowlang::mlkem::{keygen, encaps, decaps, MLKEM768};
//!
//! let (ek, dk) = keygen(&MLKEM768);
//! let (ct, secret_a) = encaps(&MLKEM768, &ek).unwrap();
//! let secret_b = decaps(&MLKEM768, &dk, &ct).unwrap();
//! assert_eq!(secret_a, secret_b);
//! ```

use crate::rand::secure_bytes;
use crate::sha3::{sha3_256, sha3_512, Keccak};

const N: usize = 256;
const Q: u32 = 3329;
/// floor(2^36 / q), for the multiply-shift division by q.
const BARRETT: u64 = 20642678;

/// Length of the shared secret, for every parameter set.
pub const SS_LEN: usize = 32;

/// An ML-KEM parameter set (FIPS 203 table 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
  pub k: usize,
  pub eta1: usize,
  pub eta2: usize,
  pub du: u32,
  pub dv: u32,
}

/// Security category 1 (about AES-128).
pub const MLKEM512: Params = Params { k: 2, eta1: 3, eta2: 2, du: 10, dv: 4 };
/// Security category 3 (about AES-192). The general-purpose default.
pub const MLKEM768: Params = Params { k: 3, eta1: 2, eta2: 2, du: 10, dv: 4 };
/// Security category 5 (about AES-256). The CNSA 2.0 parameter set.
pub const MLKEM1024: Params = Params { k: 4, eta1: 2, eta2: 2, du: 11, dv: 5 };

impl Params {
  /// Encapsulation (public) key length in bytes: 800, 1184 or 1568.
  pub const fn ek_len(&self) -> usize { 384 * self.k + 32 }
  /// Decapsulation (private) key length in bytes: 1632, 2400 or 3168.
  pub const fn dk_len(&self) -> usize { 768 * self.k + 96 }
  /// Ciphertext length in bytes: 768, 1088 or 1568.
  pub const fn ct_len(&self) -> usize { 32 * (self.du as usize * self.k + self.dv as usize) }
}

type Poly = [u16; N];

// ---- arithmetic mod q, constant time ----

/// (t / q, t % q) for any u32, without a division instruction.
#[inline(always)]
fn divrem(t: u32) -> (u32, u32) {
  let q0 = ((t as u64 * BARRETT) >> 36) as u32; // floor(t/q) or one less
  let r = t - q0 * Q;                           // in [0, 2q)
  let ge = 1 ^ (r.wrapping_sub(Q) >> 31);       // 1 when r >= q
  (q0 + ge, r - ge * Q)
}

#[inline(always)]
fn add(a: u16, b: u16) -> u16 { divrem(a as u32 + b as u32).1 as u16 }
#[inline(always)]
fn sub(a: u16, b: u16) -> u16 { divrem(a as u32 + Q - b as u32).1 as u16 }
#[inline(always)]
fn mul(a: u16, b: u16) -> u16 { divrem(a as u32 * b as u32).1 as u16 }

const fn powmod(base: u32, mut e: u32) -> u32 {
  let mut r = 1u32;
  let mut b = base % Q;
  while e > 0 {
    if e & 1 == 1 { r = r * b % Q; }
    b = b * b % Q;
    e >>= 1;
  }
  r
}

const fn bitrev7(x: u32) -> u32 {
  let mut r = 0;
  let mut i = 0;
  while i < 7 {
    r |= ((x >> i) & 1) << (6 - i);
    i += 1;
  }
  r
}

/// zeta^BitRev7(i), zeta = 17 (FIPS 203 appendix A, first table).
const ZETAS: [u16; 128] = {
  let mut z = [0u16; 128];
  let mut i = 0;
  while i < 128 {
    z[i] = powmod(17, bitrev7(i as u32)) as u16;
    i += 1;
  }
  z
};

/// zeta^(2*BitRev7(i)+1) (FIPS 203 appendix A, second table).
const GAMMAS: [u16; 128] = {
  let mut z = [0u16; 128];
  let mut i = 0;
  while i < 128 {
    z[i] = powmod(17, 2 * bitrev7(i as u32) + 1) as u16;
    i += 1;
  }
  z
};

/// FIPS 203 algorithm 9.
fn ntt(f: &mut Poly) {
  let mut i = 1;
  let mut len = 128;
  while len >= 2 {
    let mut start = 0;
    while start < N {
      let zeta = ZETAS[i];
      i += 1;
      for j in start..start + len {
        let t = mul(zeta, f[j + len]);
        f[j + len] = sub(f[j], t);
        f[j] = add(f[j], t);
      }
      start += 2 * len;
    }
    len /= 2;
  }
}

/// FIPS 203 algorithm 10.
fn intt(f: &mut Poly) {
  let mut i = 127;
  let mut len = 2;
  while len <= 128 {
    let mut start = 0;
    while start < N {
      let zeta = ZETAS[i];
      i -= 1;
      for j in start..start + len {
        let t = f[j];
        f[j] = add(t, f[j + len]);
        f[j + len] = mul(zeta, sub(f[j + len], t));
      }
      start += 2 * len;
    }
    len *= 2;
  }
  for c in f.iter_mut() { *c = mul(*c, 3303); }
}

/// acc += a * b in the NTT domain (FIPS 203 algorithms 11 and 12).
fn mul_acc(acc: &mut Poly, a: &Poly, b: &Poly) {
  for i in 0..128 {
    let (a0, a1, b0, b1) = (a[2 * i], a[2 * i + 1], b[2 * i], b[2 * i + 1]);
    let c0 = add(mul(a0, b0), mul(mul(a1, b1), GAMMAS[i]));
    let c1 = add(mul(a0, b1), mul(a1, b0));
    acc[2 * i] = add(acc[2 * i], c0);
    acc[2 * i + 1] = add(acc[2 * i + 1], c1);
  }
}

fn poly_add(a: &mut Poly, b: &Poly) {
  for i in 0..N { a[i] = add(a[i], b[i]); }
}

// ---- encoding and compression ----

/// ByteEncode_d: 256 d-bit values, little-endian bit order.
fn encode(d: u32, f: &Poly, out: &mut Vec<u8>) {
  let mut acc = 0u32;
  let mut bits = 0u32;
  for &c in f.iter() {
    acc |= (c as u32) << bits;
    bits += d;
    while bits >= 8 {
      out.push(acc as u8);
      acc >>= 8;
      bits -= 8;
    }
  }
}

/// ByteDecode_d without the mod-q step: for d = 12 the values may be >= q.
fn decode(d: u32, b: &[u8]) -> Poly {
  let mut f = [0u16; N];
  let mask = (1u32 << d) - 1;
  let mut acc = 0u32;
  let mut bits = 0u32;
  let mut p = 0;
  for c in f.iter_mut() {
    while bits < d {
      acc |= (b[p] as u32) << bits;
      p += 1;
      bits += 8;
    }
    *c = (acc & mask) as u16;
    acc >>= d;
    bits -= d;
  }
  f
}

/// ByteDecode_12: values reduced mod q.
fn decode12(b: &[u8]) -> Poly {
  let mut f = decode(12, b);
  for c in f.iter_mut() { *c = divrem(*c as u32).1 as u16; }
  f
}

/// Compress_d: round(2^d / q * x) mod 2^d.
fn compress(d: u32, f: &mut Poly) {
  let mask = (1u32 << d) - 1;
  for c in f.iter_mut() { *c = (divrem(((*c as u32) << d) + 1664).0 & mask) as u16; }
}

/// Decompress_d: round(q / 2^d * y).
fn decompress(d: u32, f: &mut Poly) {
  for c in f.iter_mut() { *c = ((*c as u32 * Q + (1 << (d - 1))) >> d) as u16; }
}

// ---- sampling ----

/// SampleNTT (algorithm 7) for matrix entry A[i][j]. Public data only.
fn sample_ntt(rho: &[u8], i: usize, j: usize) -> Poly {
  let mut xof = Keccak::shake128();
  xof.update(rho);
  xof.update(&[j as u8, i as u8]);
  let mut f = [0u16; N];
  let mut n = 0;
  let mut buf = [0u8; 168];
  while n < N {
    xof.squeeze(&mut buf);
    for c in buf.chunks_exact(3) {
      let d1 = c[0] as u16 | ((c[1] as u16 & 0x0f) << 8);
      let d2 = (c[1] as u16 >> 4) | ((c[2] as u16) << 4);
      if (d1 as u32) < Q && n < N { f[n] = d1; n += 1; }
      if (d2 as u32) < Q && n < N { f[n] = d2; n += 1; }
    }
  }
  f
}

/// The k x k matrix A-hat, row-major.
fn gen_matrix(p: &Params, rho: &[u8]) -> Vec<Poly> {
  let mut a = Vec::with_capacity(p.k * p.k);
  for i in 0..p.k {
    for j in 0..p.k { a.push(sample_ntt(rho, i, j)); }
  }
  a
}

/// SamplePolyCBD_eta(PRF_eta(seed, nonce)) (algorithm 8).
fn sample_cbd(eta: usize, seed: &[u8], nonce: u8) -> Poly {
  let mut xof = Keccak::shake256();
  xof.update(seed);
  xof.update(&[nonce]);
  let mut b = [0u8; 192];
  let b = &mut b[..64 * eta];
  xof.squeeze(b);
  let bit = |i: usize| ((b[i >> 3] >> (i & 7)) & 1) as u32;
  let mut f = [0u16; N];
  for i in 0..N {
    let mut x = 0;
    let mut y = 0;
    for j in 0..eta {
      x += bit(2 * i * eta + j);
      y += bit(2 * i * eta + eta + j);
    }
    f[i] = divrem(x + Q - y).1 as u16;
  }
  f
}

// ---- K-PKE (FIPS 203 section 5) ----

fn pke_keygen(p: &Params, d: &[u8; 32]) -> (Vec<u8>, Vec<u8>) {
  let mut seed = [0u8; 33];
  seed[..32].copy_from_slice(d);
  seed[32] = p.k as u8;
  let g = sha3_512(&seed);
  let (rho, sigma) = g.split_at(32);
  let a = gen_matrix(p, rho);
  let mut nonce = 0u8;
  let mut s = Vec::with_capacity(p.k);
  for _ in 0..p.k {
    let mut x = sample_cbd(p.eta1, sigma, nonce);
    nonce += 1;
    ntt(&mut x);
    s.push(x);
  }
  let mut ek = Vec::with_capacity(p.ek_len());
  for i in 0..p.k {
    let mut t = sample_cbd(p.eta1, sigma, nonce);
    nonce += 1;
    ntt(&mut t);
    for j in 0..p.k { mul_acc(&mut t, &a[i * p.k + j], &s[j]); }
    encode(12, &t, &mut ek);
  }
  ek.extend_from_slice(rho);
  let mut dk = Vec::with_capacity(384 * p.k);
  for x in s.iter() { encode(12, x, &mut dk); }
  (ek, dk)
}

fn pke_encrypt(p: &Params, ek: &[u8], m: &[u8], r: &[u8]) -> Vec<u8> {
  let k = p.k;
  let rho = &ek[384 * k..];
  let a = gen_matrix(p, rho);
  let mut nonce = 0u8;
  let mut y = Vec::with_capacity(k);
  for _ in 0..k {
    let mut x = sample_cbd(p.eta1, r, nonce);
    nonce += 1;
    ntt(&mut x);
    y.push(x);
  }
  let mut ct = Vec::with_capacity(p.ct_len());
  for i in 0..k {
    let e1 = sample_cbd(p.eta2, r, nonce);
    nonce += 1;
    let mut u = [0u16; N];
    for j in 0..k { mul_acc(&mut u, &a[j * k + i], &y[j]); }
    intt(&mut u);
    poly_add(&mut u, &e1);
    compress(p.du, &mut u);
    encode(p.du, &u, &mut ct);
  }
  let e2 = sample_cbd(p.eta2, r, nonce);
  let mut v = [0u16; N];
  for j in 0..k {
    let t = decode12(&ek[384 * j..384 * (j + 1)]);
    mul_acc(&mut v, &t, &y[j]);
  }
  intt(&mut v);
  poly_add(&mut v, &e2);
  let mut mu = decode(1, m);
  for c in mu.iter_mut() { *c = (0u16.wrapping_sub(*c)) & 1665; } // Decompress_1
  poly_add(&mut v, &mu);
  compress(p.dv, &mut v);
  encode(p.dv, &v, &mut ct);
  ct
}

fn pke_decrypt(p: &Params, dk: &[u8], ct: &[u8]) -> [u8; 32] {
  let k = p.k;
  let ulen = 32 * p.du as usize;
  let mut w = [0u16; N];
  for j in 0..k {
    let mut u = decode(p.du, &ct[ulen * j..ulen * (j + 1)]);
    decompress(p.du, &mut u);
    ntt(&mut u);
    let s = decode12(&dk[384 * j..384 * (j + 1)]);
    mul_acc(&mut w, &s, &u);
  }
  intt(&mut w);
  let mut v = decode(p.dv, &ct[ulen * k..]);
  decompress(p.dv, &mut v);
  for i in 0..N { w[i] = sub(v[i], w[i]); }
  compress(1, &mut w);
  let mut m = Vec::with_capacity(32);
  encode(1, &w, &mut m);
  let mut out = [0u8; 32];
  out.copy_from_slice(&m);
  out
}

// ---- ML-KEM (FIPS 203 sections 6 and 7) ----

/// True when `ek` is a well-formed encapsulation key for `p`: the right
/// length and every coefficient below q (FIPS 203 section 7.2).
pub fn check_ek(p: &Params, ek: &[u8]) -> bool {
  if ek.len() != p.ek_len() { return false; }
  for j in 0..p.k {
    let t = decode(12, &ek[384 * j..384 * (j + 1)]);
    if t.iter().any(|&c| c as u32 >= Q) { return false; }
  }
  true
}

/// True when `dk` is a well-formed decapsulation key for `p`: the right
/// length and its stored hash matches its embedded encapsulation key
/// (FIPS 203 section 7.3).
pub fn check_dk(p: &Params, dk: &[u8]) -> bool {
  if dk.len() != p.dk_len() { return false; }
  let k = p.k;
  let h = sha3_256(&dk[384 * k..768 * k + 32]);
  ct_ne(&h, &dk[768 * k + 32..768 * k + 64]) == 0
}

/// 0xff when the slices differ, 0 when equal, in constant time.
fn ct_ne(a: &[u8], b: &[u8]) -> u8 {
  let mut acc = 0u8;
  for (x, y) in a.iter().zip(b.iter()) { acc |= x ^ y; }
  ((acc as u16).wrapping_neg() >> 8) as u8
}

/// Deterministic key generation from the two 32-byte seeds `d` and `z`
/// (ML-KEM.KeyGen_internal). For test vectors and for callers that store a
/// seed instead of the expanded key; both seeds must be secret and random.
/// Returns (encapsulation key, decapsulation key).
pub fn keygen_derand(p: &Params, d: &[u8; 32], z: &[u8; 32]) -> (Vec<u8>, Vec<u8>) {
  let (ek, mut dk) = pke_keygen(p, d);
  dk.reserve(p.dk_len() - dk.len());
  dk.extend_from_slice(&ek);
  dk.extend_from_slice(&sha3_256(&ek));
  dk.extend_from_slice(z);
  (ek, dk)
}

/// Generates a key pair: (encapsulation key to publish, decapsulation key
/// to keep secret).
pub fn keygen(p: &Params) -> (Vec<u8>, Vec<u8>) {
  let mut d = [0u8; 32];
  let mut z = [0u8; 32];
  secure_bytes(&mut d);
  secure_bytes(&mut z);
  keygen_derand(p, &d, &z)
}

/// Deterministic encapsulation with the 32-byte randomness `m`
/// (ML-KEM.Encaps_internal). For test vectors; use `encaps` otherwise.
pub fn encaps_derand(p: &Params, ek: &[u8], m: &[u8; 32]) -> Result<(Vec<u8>, [u8; SS_LEN]), &'static str> {
  if !check_ek(p, ek) { return Err("mlkem: invalid encapsulation key"); }
  let mut gin = [0u8; 64];
  gin[..32].copy_from_slice(m);
  gin[32..].copy_from_slice(&sha3_256(ek));
  let g = sha3_512(&gin);
  let ct = pke_encrypt(p, ek, m, &g[32..]);
  let mut ss = [0u8; SS_LEN];
  ss.copy_from_slice(&g[..32]);
  Ok((ct, ss))
}

/// Encapsulates to `ek`: returns (ciphertext to send, shared secret).
/// Errs when `ek` is not a well-formed key for `p`.
pub fn encaps(p: &Params, ek: &[u8]) -> Result<(Vec<u8>, [u8; SS_LEN]), &'static str> {
  let mut m = [0u8; 32];
  secure_bytes(&mut m);
  encaps_derand(p, ek, &m)
}

/// Decapsulates `ct` with `dk` and returns the shared secret. Errs only on
/// malformed input (wrong lengths, or a decapsulation key whose hash check
/// fails). A well-formed but wrong or tampered ciphertext does NOT err: it
/// returns a pseudorandom secret that the sender does not share.
pub fn decaps(p: &Params, dk: &[u8], ct: &[u8]) -> Result<[u8; SS_LEN], &'static str> {
  if ct.len() != p.ct_len() { return Err("mlkem: invalid ciphertext length"); }
  if !check_dk(p, dk) { return Err("mlkem: invalid decapsulation key"); }
  let k = p.k;
  let ek = &dk[384 * k..768 * k + 32];
  let h = &dk[768 * k + 32..768 * k + 64];
  let z = &dk[768 * k + 64..];
  let m = pke_decrypt(p, &dk[..384 * k], ct);
  let mut gin = [0u8; 64];
  gin[..32].copy_from_slice(&m);
  gin[32..].copy_from_slice(h);
  let g = sha3_512(&gin);
  let mut reject = [0u8; SS_LEN];
  let mut j = Keccak::shake256();
  j.update(z);
  j.update(ct);
  j.squeeze(&mut reject);
  let ct2 = pke_encrypt(p, ek, &m, &g[32..]);
  let mask = ct_ne(ct, &ct2);
  let mut ss = [0u8; SS_LEN];
  for i in 0..SS_LEN { ss[i] = g[i] ^ (mask & (g[i] ^ reject[i])); }
  Ok(ss)
}
