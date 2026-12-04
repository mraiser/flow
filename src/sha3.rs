//! Vendored SHA-3 and SHAKE (FIPS 202), dependency-free, alongside the
//! vendored BLAKE2b, X25519 and ChaCha20-Poly1305. It exists for ML-KEM
//! (`mlkem.rs`, FIPS 203), which is specified in terms of SHA3-256,
//! SHA3-512, SHAKE128 and SHAKE256, and is usable on its own.
//!
//! Keccak-f[1600] is AND/NOT/XOR/rotate on 64-bit lanes with no table
//! lookups or data-dependent branches, so it runs in constant time.
//!
//! Verified against the FIPS 202 example digests and against an independent
//! implementation in `tests/sha3.rs`.
//!
//! ```
//! use flowlang::sha3::{sha3_256, Keccak};
//!
//! let digest = sha3_256(b"abc");
//! assert_eq!(digest[0], 0x3a);
//!
//! // Extendable output: absorb, then squeeze as much as needed.
//! let mut xof = Keccak::shake128();
//! xof.update(b"seed");
//! let mut out = [0u8; 100];
//! xof.squeeze(&mut out);
//! ```

const RC: [u64; 24] = [
  0x0000000000000001, 0x0000000000008082, 0x800000000000808a, 0x8000000080008000,
  0x000000000000808b, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
  0x000000000000008a, 0x0000000000000088, 0x0000000080008009, 0x000000008000000a,
  0x000000008000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
  0x8000000000008002, 0x8000000000000080, 0x000000000000800a, 0x800000008000000a,
  0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
];
const ROTC: [u32; 24] = [1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44];
const PILN: [usize; 24] = [10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1];

/// The Keccak-f[1600] permutation (FIPS 202 section 3.3) on 25 little-endian lanes.
pub fn keccak_f1600(st: &mut [u64; 25]) {
  for rc in RC.iter() {
    let mut bc = [0u64; 5];
    for i in 0..5 { bc[i] = st[i] ^ st[i + 5] ^ st[i + 10] ^ st[i + 15] ^ st[i + 20]; }
    for i in 0..5 {
      let t = bc[(i + 4) % 5] ^ bc[(i + 1) % 5].rotate_left(1);
      for j in (0..25).step_by(5) { st[j + i] ^= t; }
    }
    let mut t = st[1];
    for i in 0..24 {
      let j = PILN[i];
      let b = st[j];
      st[j] = t.rotate_left(ROTC[i]);
      t = b;
    }
    for j in (0..25).step_by(5) {
      for i in 0..5 { bc[i] = st[j + i]; }
      for i in 0..5 { st[j + i] ^= !bc[(i + 1) % 5] & bc[(i + 2) % 5]; }
    }
    st[0] ^= *rc;
  }
}

/// The Keccak sponge: absorb with `update`, then read output with `squeeze`.
/// The first `squeeze` pads and closes the input; `update` after that panics.
#[derive(Clone)]
pub struct Keccak {
  st: [u64; 25],
  rate: usize,
  pos: usize,
  ds: u8,
  squeezing: bool,
}

impl Keccak {
  /// A sponge with the given rate in bytes and domain-separation suffix
  /// (0x06 for SHA-3, 0x1f for SHAKE).
  pub fn new(rate: usize, ds: u8) -> Keccak {
    assert!(rate > 0 && rate < 200 && rate % 8 == 0, "keccak: bad rate");
    Keccak { st: [0u64; 25], rate, pos: 0, ds, squeezing: false }
  }
  pub fn sha3_224() -> Keccak { Keccak::new(144, 0x06) }
  pub fn sha3_256() -> Keccak { Keccak::new(136, 0x06) }
  pub fn sha3_384() -> Keccak { Keccak::new(104, 0x06) }
  pub fn sha3_512() -> Keccak { Keccak::new(72, 0x06) }
  pub fn shake128() -> Keccak { Keccak::new(168, 0x1f) }
  pub fn shake256() -> Keccak { Keccak::new(136, 0x1f) }

  #[inline(always)]
  fn xor_byte(&mut self, i: usize, b: u8) { self.st[i >> 3] ^= (b as u64) << (8 * (i & 7)); }

  /// Absorbs more input.
  pub fn update(&mut self, data: &[u8]) {
    assert!(!self.squeezing, "keccak: update after squeeze");
    for &b in data {
      self.xor_byte(self.pos, b);
      self.pos += 1;
      if self.pos == self.rate {
        keccak_f1600(&mut self.st);
        self.pos = 0;
      }
    }
  }

  /// Writes the next `out.len()` output bytes. May be called repeatedly;
  /// the result is the same as one call for the total length.
  pub fn squeeze(&mut self, out: &mut [u8]) {
    if !self.squeezing {
      let (ds, pos, last) = (self.ds, self.pos, self.rate - 1);
      self.xor_byte(pos, ds);
      self.xor_byte(last, 0x80);
      self.pos = self.rate;
      self.squeezing = true;
    }
    for o in out.iter_mut() {
      if self.pos == self.rate {
        keccak_f1600(&mut self.st);
        self.pos = 0;
      }
      *o = (self.st[self.pos >> 3] >> (8 * (self.pos & 7))) as u8;
      self.pos += 1;
    }
  }
}

fn fixed<const N: usize>(mut k: Keccak, data: &[u8]) -> [u8; N] {
  let mut out = [0u8; N];
  k.update(data);
  k.squeeze(&mut out);
  out
}

pub fn sha3_224(data: &[u8]) -> [u8; 28] { fixed(Keccak::sha3_224(), data) }
pub fn sha3_256(data: &[u8]) -> [u8; 32] { fixed(Keccak::sha3_256(), data) }
pub fn sha3_384(data: &[u8]) -> [u8; 48] { fixed(Keccak::sha3_384(), data) }
pub fn sha3_512(data: &[u8]) -> [u8; 64] { fixed(Keccak::sha3_512(), data) }

/// SHAKE128 of `data`, `outlen` bytes.
pub fn shake128(data: &[u8], outlen: usize) -> Vec<u8> {
  let mut k = Keccak::shake128();
  let mut out = vec![0u8; outlen];
  k.update(data);
  k.squeeze(&mut out);
  out
}

/// SHAKE256 of `data`, `outlen` bytes.
pub fn shake256(data: &[u8], outlen: usize) -> Vec<u8> {
  let mut k = Keccak::shake256();
  let mut out = vec![0u8; outlen];
  k.update(data);
  k.squeeze(&mut out);
  out
}
