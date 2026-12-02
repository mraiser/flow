// ChaCha20-Poly1305 authenticated encryption (RFC 8439), dependency-free.
//
// ChaCha20 is add-rotate-xor on 32-bit words with no secret-dependent table
// lookups or branches, so it runs in constant time on any CPU. Poly1305 uses
// the radix-2^26 representation (five 26-bit limbs, u64 products) with a
// branch-free final reduction. open() verifies the tag in constant time and
// never decrypts unauthenticated data.
//
// Nonces MUST never repeat under one key. Callers derive a fresh key per
// connection and use a strictly increasing counter as the nonce.

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;

const HIBIT: u32 = 1 << 24;
const M26: u32 = 0x3ff_ffff;

#[inline(always)]
fn le32(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

#[inline(always)]
fn qr(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
  s[a] = s[a].wrapping_add(s[b]); s[d] ^= s[a]; s[d] = s[d].rotate_left(16);
  s[c] = s[c].wrapping_add(s[d]); s[b] ^= s[c]; s[b] = s[b].rotate_left(12);
  s[a] = s[a].wrapping_add(s[b]); s[d] ^= s[a]; s[d] = s[d].rotate_left(8);
  s[c] = s[c].wrapping_add(s[d]); s[b] ^= s[c]; s[b] = s[b].rotate_left(7);
}

/// The ChaCha quarter round (RFC 8439 2.1), exposed for test vectors.
pub fn quarter_round(a: u32, b: u32, c: u32, d: u32) -> (u32, u32, u32, u32) {
  let mut s = [0u32; 16];
  s[0] = a; s[1] = b; s[2] = c; s[3] = d;
  qr(&mut s, 0, 1, 2, 3);
  (s[0], s[1], s[2], s[3])
}

/// One 64-byte ChaCha20 keystream block (RFC 8439 2.3).
pub fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
  let mut init = [0u32; 16];
  init[0] = 0x6170_7865; init[1] = 0x3320_646e; init[2] = 0x7962_2d32; init[3] = 0x6b20_6574;
  for i in 0..8 { init[4 + i] = le32(&key[4 * i..]); }
  init[12] = counter;
  for i in 0..3 { init[13 + i] = le32(&nonce[4 * i..]); }
  let mut s = init;
  for _ in 0..10 {
    qr(&mut s, 0, 4, 8, 12); qr(&mut s, 1, 5, 9, 13); qr(&mut s, 2, 6, 10, 14); qr(&mut s, 3, 7, 11, 15);
    qr(&mut s, 0, 5, 10, 15); qr(&mut s, 1, 6, 11, 12); qr(&mut s, 2, 7, 8, 13); qr(&mut s, 3, 4, 9, 14);
  }
  let mut out = [0u8; 64];
  for i in 0..16 { out[4 * i..4 * i + 4].copy_from_slice(&s[i].wrapping_add(init[i]).to_le_bytes()); }
  out
}

/// XORs data with the ChaCha20 keystream starting at block `counter`
/// (RFC 8439 2.4). Encryption and decryption are the same operation.
pub fn chacha20_xor(key: &[u8; 32], counter: u32, nonce: &[u8; 12], data: &mut [u8]) {
  let blocks = ((data.len() + 63) / 64) as u64;
  assert!(counter as u64 + blocks <= 1u64 << 32, "chacha20: block counter would wrap");
  let mut ctr = counter;
  for chunk in data.chunks_mut(64) {
    let ks = chacha20_block(key, ctr, nonce);
    for (b, k) in chunk.iter_mut().zip(ks.iter()) { *b ^= *k; }
    ctr = ctr.wrapping_add(1);
  }
}

struct Poly1305 { r: [u32; 5], s: [u32; 4], h: [u32; 5] }

impl Poly1305 {
  fn new(key: &[u8; 32]) -> Poly1305 {
    // r is clamped per RFC 8439 2.5 while splitting into 26-bit limbs.
    let r = [
      le32(&key[0..]) & 0x3ff_ffff,
      (le32(&key[3..]) >> 2) & 0x3ff_ff03,
      (le32(&key[6..]) >> 4) & 0x3ff_c0ff,
      (le32(&key[9..]) >> 6) & 0x3f0_3fff,
      (le32(&key[12..]) >> 8) & 0x00f_ffff,
    ];
    let s = [le32(&key[16..]), le32(&key[20..]), le32(&key[24..]), le32(&key[28..])];
    Poly1305 { r, s, h: [0; 5] }
  }

  fn block(&mut self, m: &[u8; 16], hibit: u32) {
    let r0 = self.r[0] as u64; let r1 = self.r[1] as u64; let r2 = self.r[2] as u64;
    let r3 = self.r[3] as u64; let r4 = self.r[4] as u64;
    let s1 = r1 * 5; let s2 = r2 * 5; let s3 = r3 * 5; let s4 = r4 * 5;
    let h0 = (self.h[0] + (le32(&m[0..]) & M26)) as u64;
    let h1 = (self.h[1] + ((le32(&m[3..]) >> 2) & M26)) as u64;
    let h2 = (self.h[2] + ((le32(&m[6..]) >> 4) & M26)) as u64;
    let h3 = (self.h[3] + ((le32(&m[9..]) >> 6) & M26)) as u64;
    let h4 = (self.h[4] + ((le32(&m[12..]) >> 8) | hibit)) as u64;
    let d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
    let mut d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
    let mut d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
    let mut d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
    let mut d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;
    let mut c = d0 >> 26; let n0 = d0 & M26 as u64;
    d1 += c; c = d1 >> 26; let mut n1 = d1 & M26 as u64;
    d2 += c; c = d2 >> 26; let n2 = d2 & M26 as u64;
    d3 += c; c = d3 >> 26; let n3 = d3 & M26 as u64;
    d4 += c; c = d4 >> 26; let n4 = d4 & M26 as u64;
    let t0 = n0 + c * 5; let n0 = t0 & M26 as u64; n1 += t0 >> 26;
    self.h = [n0 as u32, n1 as u32, n2 as u32, n3 as u32, n4 as u32];
  }

  /// Absorb data as whole 16-byte blocks, zero-padding the last one
  /// (the AEAD construction's pad16; padding bytes are message bytes).
  fn padded(&mut self, data: &[u8]) {
    for chunk in data.chunks(16) {
      let mut b = [0u8; 16];
      b[..chunk.len()].copy_from_slice(chunk);
      self.block(&b, HIBIT);
    }
  }

  fn finish(self) -> [u8; 16] {
    let mut h = self.h;
    let mut c;
    c = h[1] >> 26; h[1] &= M26; h[2] += c;
    c = h[2] >> 26; h[2] &= M26; h[3] += c;
    c = h[3] >> 26; h[3] &= M26; h[4] += c;
    c = h[4] >> 26; h[4] &= M26; h[0] += c * 5;
    c = h[0] >> 26; h[0] &= M26; h[1] += c;
    // g = h + 5 - 2^130; select g when it is non-negative (h >= p), branch-free.
    let mut g = [0u32; 5];
    g[0] = h[0].wrapping_add(5); c = g[0] >> 26; g[0] &= M26;
    g[1] = h[1].wrapping_add(c); c = g[1] >> 26; g[1] &= M26;
    g[2] = h[2].wrapping_add(c); c = g[2] >> 26; g[2] &= M26;
    g[3] = h[3].wrapping_add(c); c = g[3] >> 26; g[3] &= M26;
    g[4] = h[4].wrapping_add(c).wrapping_sub(1 << 26);
    let mask = (g[4] >> 31).wrapping_sub(1);
    for i in 0..5 { h[i] = (h[i] & !mask) | (g[i] & mask); }
    let w0 = h[0] | (h[1] << 26);
    let w1 = (h[1] >> 6) | (h[2] << 20);
    let w2 = (h[2] >> 12) | (h[3] << 14);
    let w3 = (h[3] >> 18) | (h[4] << 8);
    let mut out = [0u8; 16];
    let mut f = w0 as u64 + self.s[0] as u64; out[0..4].copy_from_slice(&(f as u32).to_le_bytes());
    f = w1 as u64 + self.s[1] as u64 + (f >> 32); out[4..8].copy_from_slice(&(f as u32).to_le_bytes());
    f = w2 as u64 + self.s[2] as u64 + (f >> 32); out[8..12].copy_from_slice(&(f as u32).to_le_bytes());
    f = w3 as u64 + self.s[3] as u64 + (f >> 32); out[12..16].copy_from_slice(&(f as u32).to_le_bytes());
    out
  }
}

/// Poly1305 one-time authenticator over a message (RFC 8439 2.5).
/// The key must never be reused.
pub fn poly1305(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
  let mut p = Poly1305::new(key);
  let full = msg.len() / 16 * 16;
  for chunk in msg[..full].chunks(16) {
    let mut b = [0u8; 16];
    b.copy_from_slice(chunk);
    p.block(&b, HIBIT);
  }
  let rest = &msg[full..];
  if !rest.is_empty() {
    let mut b = [0u8; 16];
    b[..rest.len()].copy_from_slice(rest);
    b[rest.len()] = 1;
    p.block(&b, 0);
  }
  p.finish()
}

/// The Poly1305 one-time key for an AEAD message (RFC 8439 2.6).
pub fn poly1305_key_gen(key: &[u8; 32], nonce: &[u8; 12]) -> [u8; 32] {
  let block = chacha20_block(key, 0, nonce);
  let mut otk = [0u8; 32];
  otk.copy_from_slice(&block[..32]);
  otk
}

fn aead_tag(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
  let mut p = Poly1305::new(&poly1305_key_gen(key, nonce));
  p.padded(aad);
  p.padded(ciphertext);
  let mut lens = [0u8; 16];
  lens[..8].copy_from_slice(&(aad.len() as u64).to_le_bytes());
  lens[8..].copy_from_slice(&(ciphertext.len() as u64).to_le_bytes());
  p.block(&lens, HIBIT);
  p.finish()
}

/// Constant-time equality for equal-length secrets.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
  if a.len() != b.len() { return false; }
  let mut d = 0u8;
  for i in 0..a.len() { d |= a[i] ^ b[i]; }
  core::hint::black_box(d) == 0
}

/// AEAD encrypt (RFC 8439 2.8): returns ciphertext || 16-byte tag.
pub fn seal(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
  let mut out = Vec::with_capacity(plaintext.len() + TAG_LEN);
  out.extend_from_slice(plaintext);
  chacha20_xor(key, 1, nonce, &mut out);
  let tag = aead_tag(key, nonce, aad, &out);
  out.extend_from_slice(&tag);
  out
}

/// AEAD decrypt: None unless the tag verifies. Nothing is decrypted before
/// the tag has been checked.
pub fn open(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
  if sealed.len() < TAG_LEN { return None; }
  let (ct, tag) = sealed.split_at(sealed.len() - TAG_LEN);
  let expected = aead_tag(key, nonce, aad, ct);
  if !ct_eq(&expected, tag) { return None; }
  let mut out = ct.to_vec();
  chacha20_xor(key, 1, nonce, &mut out);
  Some(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn hex(s: &str) -> Vec<u8> {
    let s: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
  }
  fn k32(v: &[u8]) -> [u8; 32] { let mut a = [0u8; 32]; a.copy_from_slice(v); a }
  fn n12(v: &[u8]) -> [u8; 12] { let mut a = [0u8; 12]; a.copy_from_slice(v); a }
  const SUNSCREEN: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

  #[test]
  fn rfc8439_2_1_1_quarter_round() {
    assert_eq!(quarter_round(0x11111111, 0x01020304, 0x9b8d6f43, 0x01234567),
               (0xea2a92f4, 0xcb1cf8ce, 0x4581472e, 0x5881c4bb));
  }

  #[test]
  fn rfc8439_2_3_2_block() {
    let key = k32(&(0u8..32).collect::<Vec<u8>>());
    let nonce = n12(&hex("000000090000004a00000000"));
    let out = chacha20_block(&key, 1, &nonce);
    assert_eq!(out.to_vec(), hex("10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4e\
                                 d2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e"));
  }

  #[test]
  fn rfc8439_2_4_2_encrypt() {
    let key = k32(&(0u8..32).collect::<Vec<u8>>());
    let nonce = n12(&hex("000000000000004a00000000"));
    let mut data = SUNSCREEN.to_vec();
    chacha20_xor(&key, 1, &nonce, &mut data);
    assert_eq!(data, hex("6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0b\
                          f91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d8\
                          07ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab7793736\
                          5af90bbf74a35be6b40b8eedf2785e42874d"));
    chacha20_xor(&key, 1, &nonce, &mut data);
    assert_eq!(data, SUNSCREEN);
  }

  #[test]
  fn rfc8439_2_5_2_poly1305() {
    let key = k32(&hex("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b"));
    assert_eq!(poly1305(&key, b"Cryptographic Forum Research Group").to_vec(),
               hex("a8061dc1305136c6c22b8baf0c0127a9"));
  }

  #[test]
  fn rfc8439_2_6_2_key_gen() {
    let key = k32(&(0x80u8..0xa0).collect::<Vec<u8>>());
    let nonce = n12(&hex("000000000001020304050607"));
    assert_eq!(poly1305_key_gen(&key, &nonce).to_vec(),
               hex("8ad5a08b905f81cc815040274ab29471a833b637e3fd0da508dbb8e2fdd1a646"));
  }

  #[test]
  fn rfc8439_2_8_2_aead() {
    let key = k32(&(0x80u8..0xa0).collect::<Vec<u8>>());
    let nonce = n12(&hex("070000004041424344454647"));
    let aad = hex("50515253c0c1c2c3c4c5c6c7");
    let sealed = seal(&key, &nonce, &aad, SUNSCREEN);
    let (ct, tag) = sealed.split_at(sealed.len() - 16);
    assert_eq!(ct.to_vec(), hex("d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6\
                                 3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36\
                                 92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc\
                                 3ff4def08e4b7a9de576d26586cec64b6116"));
    assert_eq!(tag.to_vec(), hex("1ae10b594f09e26a7e902ecbd0600691"));
    assert_eq!(open(&key, &nonce, &aad, &sealed).unwrap(), SUNSCREEN);
  }

  // RFC 8439 Appendix A.3 vectors #5-#11: the carry and final-reduction edge cases.
  #[test]
  fn rfc8439_a3_poly1305_edge_cases() {
    let cases: [(&str, &str, &str); 7] = [
      ("0200000000000000000000000000000000000000000000000000000000000000",
       "ffffffffffffffffffffffffffffffff",
       "03000000000000000000000000000000"),
      ("02000000000000000000000000000000ffffffffffffffffffffffffffffffff",
       "02000000000000000000000000000000",
       "03000000000000000000000000000000"),
      ("0100000000000000000000000000000000000000000000000000000000000000",
       "fffffffffffffffffffffffffffffffff0ffffffffffffffffffffffffffffff11000000000000000000000000000000",
       "05000000000000000000000000000000"),
      ("0100000000000000000000000000000000000000000000000000000000000000",
       "fffffffffffffffffffffffffffffffffbfefefefefefefefefefefefefefefe01010101010101010101010101010101",
       "00000000000000000000000000000000"),
      ("0200000000000000000000000000000000000000000000000000000000000000",
       "fdffffffffffffffffffffffffffffff",
       "faffffffffffffffffffffffffffffff"),
      ("0100000000000000040000000000000000000000000000000000000000000000",
       "e33594d7505e43b900000000000000003394d7505e4379cd01000000000000000000000000000000000000000000000001000000000000000000000000000000",
       "14000000000000005500000000000000"),
      ("0100000000000000040000000000000000000000000000000000000000000000",
       "e33594d7505e43b900000000000000003394d7505e4379cd010000000000000000000000000000000000000000000000",
       "13000000000000000000000000000000"),
    ];
    for (i, (key, msg, tag)) in cases.iter().enumerate() {
      assert_eq!(poly1305(&k32(&hex(key)), &hex(msg)).to_vec(), hex(tag), "A.3 case {}", i + 5);
    }
  }

  #[test]
  fn tamper_is_rejected() {
    let key = k32(&(0x80u8..0xa0).collect::<Vec<u8>>());
    let nonce = n12(&hex("070000004041424344454647"));
    let aad = hex("50515253c0c1c2c3c4c5c6c7");
    let sealed = seal(&key, &nonce, &aad, SUNSCREEN);
    for i in 0..sealed.len() {
      for bit in 0..8 {
        let mut t = sealed.clone();
        t[i] ^= 1 << bit;
        assert!(open(&key, &nonce, &aad, &t).is_none(), "flip byte {} bit {}", i, bit);
      }
    }
    for i in 0..aad.len() {
      let mut a = aad.clone(); a[i] ^= 1;
      assert!(open(&key, &nonce, &a, &sealed).is_none());
    }
    for i in 0..12 {
      let mut n = nonce; n[i] ^= 1;
      assert!(open(&key, &n, &aad, &sealed).is_none());
    }
    let mut k = key; k[0] ^= 1;
    assert!(open(&k, &nonce, &aad, &sealed).is_none());
    assert!(open(&key, &nonce, &aad, &sealed[..sealed.len() - 1]).is_none());
    assert!(open(&key, &nonce, &aad, &sealed[..15]).is_none());
  }

  #[test]
  fn roundtrip_all_lengths() {
    let key = k32(&[7u8; 32]);
    let nonce = n12(&[9u8; 12]);
    for len in 0..300 {
      let pt: Vec<u8> = (0..len).map(|i| (i * 31 + 7) as u8).collect();
      let sealed = seal(&key, &nonce, b"aad", &pt);
      assert_eq!(sealed.len(), len + TAG_LEN);
      assert_eq!(open(&key, &nonce, b"aad", &sealed).unwrap(), pt);
    }
  }
}
