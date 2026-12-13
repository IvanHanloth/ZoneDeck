//! 访问密码的哈希与校验，用系统自带的 CNG（bcrypt.dll）。
//!
//! 密码统一表示成「若干步」：弹窗输入的密码是一步，按键序列每个键名一步
//! （键名见 `zonedeck_domain::hotkey::vk_to_key`）。

use windows::Win32::Security::Cryptography::{
    BCRYPT_HMAC_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDeriveKeyPBKDF2,
    BCryptGenRandom,
};
use zonedeck_common::config::guard::{GUARD_MAX_KEYS, GUARD_METHOD_KEYS, GUARD_MIN_KEYS, Guard};

const SALT_LEN: usize = 16;
const HASH_LEN: usize = 32;
/// 按键方式每按一个键就要校验一次，迭代次数须让单次校验停留在几十毫秒。
const ROUNDS: u32 = 100_000;
/// 文件里的迭代次数超过它就不算了，免得被改坏的配置卡死核心。
const MAX_ROUNDS: u32 = 5_000_000;

/// 由明文生成一份访问密码；方式不认得、内容为空或按键数不合要求时返回 `None`。
pub fn create(method: &str, steps: &[String]) -> Option<Guard> {
    let mut guard = Guard {
        method: method.to_string(),
        salt: String::new(),
        hash: String::new(),
        rounds: ROUNDS,
        length: 0,
    };
    if !guard.is_supported() || steps.is_empty() || steps.iter().any(String::is_empty) {
        return None;
    }
    if method == GUARD_METHOD_KEYS {
        if !(GUARD_MIN_KEYS..=GUARD_MAX_KEYS).contains(&steps.len()) {
            return None;
        }
        guard.length = steps.len();
    }
    let mut salt = [0u8; SALT_LEN];
    unsafe { BCryptGenRandom(None, &mut salt, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .ok()?;
    guard.salt = to_hex(&salt);
    guard.hash = to_hex(&derive(steps, &salt, ROUNDS)?);
    Some(guard)
}

/// 输入是否与密码相符。方式不认得、记录残缺或系统调用失败一律算不符。
pub fn verify(guard: &Guard, steps: &[String]) -> bool {
    if !guard.is_supported() || steps.is_empty() || !(1..=MAX_ROUNDS).contains(&guard.rounds) {
        return false;
    }
    if guard.method == GUARD_METHOD_KEYS && steps.len() != guard.length {
        return false;
    }
    let (Some(salt), Some(expected)) = (from_hex(&guard.salt), from_hex(&guard.hash)) else {
        return false;
    };
    if expected.len() != HASH_LEN {
        return false;
    }
    derive(steps, &salt, guard.rounds).is_some_and(|actual| {
        let diff = actual
            .iter()
            .zip(&expected)
            .fold(0, |d, (a, b)| d | (a ^ b));
        diff == 0
    })
}

fn derive(steps: &[String], salt: &[u8], rounds: u32) -> Option<[u8; HASH_LEN]> {
    let mut secret = steps.join("\n").into_bytes();
    let mut out = [0u8; HASH_LEN];
    let status = unsafe {
        BCryptDeriveKeyPBKDF2(
            BCRYPT_HMAC_SHA256_ALG_HANDLE,
            Some(&secret),
            Some(salt),
            rounds as u64,
            &mut out,
            0,
        )
    };
    wipe(&mut secret);
    status.ok().ok()?;
    Some(out)
}

/// 把用过的明文清零；用易失写，免得被当成无用写入优化掉。
pub fn wipe<T: Copy + Default>(buf: &mut [T]) {
    for x in buf {
        unsafe { std::ptr::write_volatile(x, T::default()) };
    }
}

/// 同 [`wipe`]，清掉一段文字明文。
pub fn wipe_text(text: String) {
    wipe(&mut text.into_bytes());
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.is_empty() || !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_common::config::guard::GUARD_METHOD_TEXT;

    fn steps(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// RFC 7914 附录给出的 PBKDF2-HMAC-SHA256 向量（取前 32 字节）。
    #[test]
    fn derivation_matches_a_published_vector() {
        let out = derive(&steps(&["passwd"]), b"salt", 1).unwrap();
        assert_eq!(
            to_hex(&out),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
    }

    #[test]
    fn only_the_right_password_passes() {
        let guard = create(GUARD_METHOD_TEXT, &steps(&["开门 Pa55"])).unwrap();
        assert!(verify(&guard, &steps(&["开门 Pa55"])));
        assert!(!verify(&guard, &steps(&["开门 pa55"])));
        assert!(!verify(&guard, &steps(&[""])));
        assert!(!verify(&guard, &[]));
        assert_eq!(guard.length, 0, "不透露密码长度");
    }

    #[test]
    fn a_key_sequence_must_match_in_order() {
        let guard = create(GUARD_METHOD_KEYS, &steps(&["Up", "Up", "A"])).unwrap();
        assert_eq!(guard.length, 3);
        assert!(verify(&guard, &steps(&["Up", "Up", "A"])));
        assert!(!verify(&guard, &steps(&["Up", "A", "Up"])));
        assert!(!verify(&guard, &steps(&["Up", "Up"])));
    }

    #[test]
    fn the_same_password_is_salted_differently_each_time() {
        let a = create(GUARD_METHOD_TEXT, &steps(&["x"])).unwrap();
        let b = create(GUARD_METHOD_TEXT, &steps(&["x"])).unwrap();
        assert_ne!(a.hash, b.hash);
    }

    #[test]
    fn unusable_secrets_are_rejected() {
        assert!(create(GUARD_METHOD_TEXT, &steps(&[""])).is_none());
        assert!(create(GUARD_METHOD_KEYS, &steps(&["A", "B"])).is_none());
        assert!(create("gesture", &steps(&["A"])).is_none());
    }

    /// 不认得的方式与残缺的记录都保持锁定。
    #[test]
    fn a_broken_or_unknown_guard_stays_locked() {
        let good = create(GUARD_METHOD_TEXT, &steps(&["x"])).unwrap();
        for bad in [
            Guard {
                method: "hello".into(),
                ..good.clone()
            },
            Guard {
                hash: String::new(),
                ..good.clone()
            },
            Guard {
                salt: "zz".into(),
                ..good.clone()
            },
            Guard {
                rounds: 0,
                ..good.clone()
            },
            Guard {
                rounds: u32::MAX,
                ..good.clone()
            },
        ] {
            assert!(!verify(&bad, &steps(&["x"])), "{bad:?}");
        }
    }
}
