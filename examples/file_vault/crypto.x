// Thin X-level policy layer over the general `System.utils.Crypto` module.
//
// The Rust module is deliberately generic (SHA-256, HMAC, PBKDF2, AES-256,
// random bytes); this class only names the choices the vault format uses.

import System.utils.Crypto
import types.{VaultBytes, VaultSpec}

export class VaultCrypto {
    public static integer[] randomBytes(integer count) {
        return Crypto.randomBytes(count);
    }

    public static integer[] deriveKey(string password, integer[] salt, integer iterations) {
        return Crypto.pbkdf2(password, salt, iterations, 32);
    }

    public static string keyCheck(integer[] key) {
        return Crypto.hmacSha256(key, VaultBytes.ofString(VaultSpec.KEY_CHECK_LABEL));
    }

    public static integer[] encrypt(
        integer[] plain,
        integer[] key,
        integer[] nonce,
        integer offset
    ) {
        return Crypto.aes256CtrXor(plain, key, nonce, offset);
    }

    public static integer[] decrypt(
        integer[] cipher,
        integer[] key,
        integer[] nonce,
        integer offset
    ) {
        return Crypto.aes256CtrXor(cipher, key, nonce, offset);
    }

    public static string chunkHash(integer[] cipher) {
        return Crypto.sha256(cipher);
    }

    public static string tag(integer[] key, string text) {
        return Crypto.hmacSha256(key, text);
    }
}
