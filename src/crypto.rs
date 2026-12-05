//! Dependency-free cryptographic helpers for the host standard library.
//!
//! The browser playground compiles this module out (`FileSystem` is host
//! only), so it stays on the CLI side of the crate. Everything here is a
//! straight port of the standard algorithms:
//!
//! * SHA-256 (FIPS 180-4)
//! * HMAC-SHA-256 (RFC 2104 / RFC 4231)
//! * PBKDF2-HMAC-SHA-256 (RFC 8018)
//! * an HMAC-SHA-256 counter-mode stream (the `streamXor` builtin)
//! * OS-backed random bytes (`/dev/urandom`)
//!
//! The X-level `System.utils.Crypto` namespace exposes these through
//! `builtins.rs`; no third-party crates are involved.

#![allow(
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::needless_range_loop
)]

// ── SHA-256 ─────────────────────────────────────────────────────────────

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Incremental state for one SHA-256 digest.
struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    block_len: usize,
    total_len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            state: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            block: [0; 64],
            block_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.block_len > 0 {
            let needed = 64 - self.block_len;
            let take = needed.min(data.len());
            self.block[self.block_len..self.block_len + take].copy_from_slice(&data[..take]);
            self.block_len += take;
            data = &data[take..];
            if self.block_len == 64 {
                let block = self.block;
                self.compress(&block);
                self.block_len = 0;
            }
        }
        let mut chunks = data.chunks_exact(64);
        for block in &mut chunks {
            let mut bytes = [0u8; 64];
            bytes.copy_from_slice(block);
            self.compress(&bytes);
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            self.block[..rest.len()].copy_from_slice(rest);
            self.block_len = rest.len();
        }
    }

    fn finish(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.block[self.block_len] = 0x80;
        self.block_len += 1;
        if self.block_len > 56 {
            for byte in &mut self.block[self.block_len..] {
                *byte = 0;
            }
            let block = self.block;
            self.compress(&block);
            self.block = [0; 64];
            self.block_len = 0;
        }
        for byte in &mut self.block[self.block_len..56] {
            *byte = 0;
        }
        self.block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.block;
        self.compress(&block);

        let mut digest = [0u8; 32];
        for (index, word) in self.state.iter().enumerate() {
            digest[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        digest
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for index in 0..16 {
            let start = index * 4;
            w[index] = u32::from_be_bytes([
                block[start],
                block[start + 1],
                block[start + 2],
                block[start + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        for (slot, value) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
}

/// SHA-256 of `data`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finish()
}

// ── HMAC-SHA-256 ────────────────────────────────────────────────────────

/// HMAC-SHA-256 of `data` keyed by `key`.
#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut normalized = [0u8; 64];
    if key.len() > 64 {
        normalized[..32].copy_from_slice(&sha256(key));
    } else {
        normalized[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0x36u8; 64];
    let mut outer_pad = [0x5cu8; 64];
    for index in 0..64 {
        inner_pad[index] ^= normalized[index];
        outer_pad[index] ^= normalized[index];
    }

    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&inner_pad);
    inner.extend_from_slice(data);
    let inner_digest = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&outer_pad);
    outer[64..].copy_from_slice(&inner_digest);
    sha256(&outer)
}

// ── PBKDF2-HMAC-SHA-256 ─────────────────────────────────────────────────

/// Derive `length` bytes from `password` and `salt` with PBKDF2.
///
/// `iterations` must be at least 1; the builtin layer caps it so a hostile
/// program cannot spin forever.
#[must_use]
pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Vec<u8> {
    let mut output = Vec::with_capacity(length);
    let mut block_number: u32 = 1;
    while output.len() < length {
        let mut message = Vec::with_capacity(salt.len() + 4);
        message.extend_from_slice(salt);
        message.extend_from_slice(&block_number.to_be_bytes());

        let mut u = hmac_sha256(password, &message);
        let mut accumulator = u;
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for (target, byte) in accumulator.iter_mut().zip(u) {
                *target ^= byte;
            }
        }

        let take = (length - output.len()).min(32);
        output.extend_from_slice(&accumulator[..take]);
        block_number = block_number.saturating_add(1);
        if block_number == u32::MAX {
            break;
        }
    }
    output
}

// ── AES-256 ─────────────────────────────────────────────────────────────

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

#[inline]
fn aes_xtime(byte: u8) -> u8 {
    (byte << 1) ^ (0x1b & ((byte >> 7).wrapping_neg()))
}

#[inline]
fn aes_sub_word(word: [u8; 4]) -> [u8; 4] {
    [
        AES_SBOX[usize::from(word[0])],
        AES_SBOX[usize::from(word[1])],
        AES_SBOX[usize::from(word[2])],
        AES_SBOX[usize::from(word[3])],
    ]
}

/// Expand a 256-bit key into fifteen 16-byte round keys.
fn aes256_expand_key(key: &[u8; 32]) -> [u8; 240] {
    let mut schedule = [0u8; 240];
    schedule[..32].copy_from_slice(key);

    let mut word = 8usize;
    let mut rcon = 1u8;
    while word < 60 {
        let mut temp = [
            schedule[(word - 1) * 4],
            schedule[(word - 1) * 4 + 1],
            schedule[(word - 1) * 4 + 2],
            schedule[(word - 1) * 4 + 3],
        ];
        if word % 8 == 0 {
            temp = aes_sub_word([temp[1], temp[2], temp[3], temp[0]]);
            temp[0] ^= rcon;
            rcon = aes_xtime(rcon);
        } else if word % 8 == 4 {
            temp = aes_sub_word(temp);
        }
        for byte in 0..4 {
            schedule[word * 4 + byte] = schedule[(word - 8) * 4 + byte] ^ temp[byte];
        }
        word += 1;
    }
    schedule
}

#[inline]
fn aes_add_round_key(state: &mut [u8; 16], round_key: &[u8]) {
    for (slot, key_byte) in state.iter_mut().zip(round_key) {
        *slot ^= *key_byte;
    }
}

fn aes256_encrypt_block_with_schedule(block: &[u8; 16], schedule: &[u8; 240]) -> [u8; 16] {
    let mut state = *block;
    aes_add_round_key(&mut state, &schedule[..16]);

    for round in 1..14 {
        for byte in &mut state {
            *byte = AES_SBOX[usize::from(*byte)];
        }

        let old = state;
        for column in 0..4 {
            for row in 0..4 {
                state[column * 4 + row] = old[((column + row) % 4) * 4 + row];
            }
        }

        for column in 0..4 {
            let index = column * 4;
            let a0 = state[index];
            let a1 = state[index + 1];
            let a2 = state[index + 2];
            let a3 = state[index + 3];
            let total = a0 ^ a1 ^ a2 ^ a3;
            state[index] ^= total ^ aes_xtime(a0 ^ a1);
            state[index + 1] ^= total ^ aes_xtime(a1 ^ a2);
            state[index + 2] ^= total ^ aes_xtime(a2 ^ a3);
            state[index + 3] ^= total ^ aes_xtime(a3 ^ a0);
        }

        aes_add_round_key(&mut state, &schedule[round * 16..round * 16 + 16]);
    }

    for byte in &mut state {
        *byte = AES_SBOX[usize::from(*byte)];
    }
    let old = state;
    for column in 0..4 {
        for row in 0..4 {
            state[column * 4 + row] = old[((column + row) % 4) * 4 + row];
        }
    }
    aes_add_round_key(&mut state, &schedule[224..240]);
    state
}

/// Encrypt one 16-byte block with AES-256 (ECB single-block primitive).
///
/// This is exposed for test vectors and protocol building blocks. Do not
/// encrypt structured data with it directly; use [`aes256_ctr_xor`] or a
/// higher-level authenticated construction.
#[must_use]
pub fn aes256_encrypt_block(key: &[u8; 32], block: &[u8; 16]) -> [u8; 16] {
    aes256_encrypt_block_with_schedule(block, &aes256_expand_key(key))
}

/// XOR `data` with the AES-256 counter-mode keystream.
///
/// `nonce` is the initial 128-bit big-endian counter block and `offset` is
/// the byte position of `data` in the whole stream, so a large payload can
/// be processed in chunks without restarting the counter. The counter is
/// incremented modulo 2^128.
#[must_use]
pub fn aes256_ctr_xor(data: &[u8], key: &[u8; 32], nonce: &[u8; 16], offset: u64) -> Vec<u8> {
    let schedule = aes256_expand_key(key);
    let mut counter = u128::from_be_bytes(*nonce).wrapping_add(u128::from(offset / 16));
    let mut skip = (offset % 16) as usize;
    let mut output = Vec::with_capacity(data.len());
    let mut position = 0usize;

    while position < data.len() {
        let block = counter.to_be_bytes();
        let keystream = aes256_encrypt_block_with_schedule(&block, &schedule);
        for &byte in &keystream[skip..] {
            if position >= data.len() {
                break;
            }
            output.push(data[position] ^ byte);
            position += 1;
        }
        skip = 0;
        counter = counter.wrapping_add(1);
    }
    output
}

// ── HMAC-CTR stream ─────────────────────────────────────────────────────

/// XOR `data` with an HMAC-SHA-256 counter-mode keystream.
///
/// The keystream is `HMAC(key, nonce || be64(counter))` blocks. `offset`
/// is the byte position of `data` in the whole stream, so callers can
/// process a large file in chunks without re-deriving earlier blocks.
#[must_use]
pub fn hmac_ctr_xor(data: &[u8], key: &[u8], nonce: &[u8], offset: u64) -> Vec<u8> {
    let mut output = Vec::with_capacity(data.len());
    let mut block_number = offset / 32;
    let mut skip = (offset % 32) as usize;
    let mut position = 0usize;
    while position < data.len() {
        let mut message = Vec::with_capacity(nonce.len() + 8);
        message.extend_from_slice(nonce);
        message.extend_from_slice(&block_number.to_be_bytes());
        let keystream = hmac_sha256(key, &message);

        for &byte in &keystream[skip..] {
            if position >= data.len() {
                break;
            }
            output.push(data[position] ^ byte);
            position += 1;
        }
        skip = 0;
        block_number = block_number.wrapping_add(1);
    }
    output
}

// ── OS entropy ──────────────────────────────────────────────────────────

/// Fill `count` bytes from the operating-system entropy source.
///
/// Linux/macOS provide `/dev/urandom`; every other host gets an error so
/// callers can fall back explicitly instead of silently using weak
/// randomness.
#[cfg(unix)]
pub fn random_bytes(count: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;

    let mut file = std::fs::File::open("/dev/urandom")?;
    let mut buffer = vec![0u8; count];
    file.read_exact(&mut buffer)?;
    Ok(buffer)
}

/// Non-Unix fallback: report that no entropy source is wired up.
#[cfg(not(unix))]
pub fn random_bytes(_count: usize) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "no operating-system entropy source is available on this platform",
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        aes256_ctr_xor, aes256_encrypt_block, hmac_ctr_xor, hmac_sha256, pbkdf2_hmac_sha256, sha256,
    };

    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;

        let mut text = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            let _ = write!(text, "{byte:02x}");
        }
        text
    }

    #[test]
    fn sha256_matches_fips_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn hmac_matches_rfc_4231_vectors() {
        let key = [0x0bu8; 20];
        assert_eq!(
            hex(&hmac_sha256(&key, b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac_sha256(
                b"key",
                b"The quick brown fox jumps over the lazy dog"
            )),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn pbkdf2_matches_known_vectors() {
        assert_eq!(
            hex(&pbkdf2_hmac_sha256(b"password", b"salt", 1, 32)),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        assert_eq!(
            hex(&pbkdf2_hmac_sha256(b"password", b"salt", 2, 32)),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
        assert_eq!(
            hex(&pbkdf2_hmac_sha256(b"password", b"salt", 4096, 32)),
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
        );
    }

    #[test]
    fn aes256_matches_fips_197_vector() {
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let block: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        assert_eq!(
            hex(&aes256_encrypt_block(&key, &block)),
            "8ea2b7ca516745bfeafc49904b496089"
        );
    }

    #[test]
    fn aes256_ctr_matches_nist_sp_800_38a() {
        let key: [u8; 32] = [
            0x60, 0x3d, 0xeb, 0x10, 0x15, 0xca, 0x71, 0xbe, 0x2b, 0x73, 0xae, 0xf0, 0x85, 0x7d,
            0x77, 0x81, 0x1f, 0x35, 0x2c, 0x07, 0x3b, 0x61, 0x08, 0xd7, 0x2d, 0x98, 0x10, 0xa3,
            0x09, 0x14, 0xdf, 0xf4,
        ];
        let nonce: [u8; 16] = [
            0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xfb, 0xfc, 0xfd,
            0xfe, 0xff,
        ];
        let plain: [u8; 64] = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a, 0xae, 0x2d, 0x8a, 0x57, 0x1e, 0x03, 0xac, 0x9c, 0x9e, 0xb7, 0x6f, 0xac,
            0x45, 0xaf, 0x8e, 0x51, 0x30, 0xc8, 0x1c, 0x46, 0xa3, 0x5c, 0xe4, 0x11, 0xe5, 0xfb,
            0xc1, 0x19, 0x1a, 0x0a, 0x52, 0xef, 0xf6, 0x9f, 0x24, 0x45, 0xdf, 0x4f, 0x9b, 0x17,
            0xad, 0x2b, 0x41, 0x7b, 0xe6, 0x6c, 0x37, 0x10,
        ];
        assert_eq!(
            hex(&aes256_ctr_xor(&plain, &key, &nonce, 0)),
            concat!(
                "601ec313775789a5b7a7f504bbf3d228",
                "f443e3ca4d62b59aca84e990cacaf5c5",
                "2b0930daa23de94ce87017ba2d84988d",
                "dfc9c58db67aada613c2dd08457941a6",
            )
        );
    }

    #[test]
    fn aes256_ctr_round_trips_across_offsets() {
        let key = [0x42u8; 32];
        let nonce = [0x24u8; 16];
        let plain: Vec<u8> = (0..1000).map(|index| (index * 53 % 256) as u8).collect();

        let whole = aes256_ctr_xor(&plain, &key, &nonce, 0);
        assert_ne!(whole, plain);

        let mut chunked = Vec::new();
        for (position, chunk) in plain.chunks(97).enumerate() {
            let offset = (position * 97) as u64;
            let cipher = aes256_ctr_xor(chunk, &key, &nonce, offset);
            chunked.extend_from_slice(&cipher);
        }
        assert_eq!(whole, chunked);

        assert_eq!(aes256_ctr_xor(&whole[37..], &key, &nonce, 37), &plain[37..]);
    }

    #[test]
    fn ctr_stream_round_trips_across_chunks() {
        let key = [7u8; 32];
        let nonce = [9u8; 16];
        let plain: Vec<u8> = (0..1000).map(|index| (index * 37 % 256) as u8).collect();

        let whole = hmac_ctr_xor(&plain, &key, &nonce, 0);
        assert_ne!(whole, plain);

        let mut chunked = Vec::new();
        for (offset, chunk) in plain.chunks(97).enumerate() {
            let cipher = hmac_ctr_xor(chunk, &key, &nonce, (offset * 97) as u64);
            chunked.extend_from_slice(&cipher);
        }
        assert_eq!(whole, chunked);

        let restored = hmac_ctr_xor(&whole, &key, &nonce, 0);
        assert_eq!(restored, plain);
    }
}
