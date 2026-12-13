//! 工作区与窗口组的访问密码：生成、校验，以及保存配置时守住没输对密码的改动。
//!
//! 校验对照的是磁盘上的配置：界面手里那份随时可改，不能拿它作准。
//! 通过校验的密码只记在本进程内存里，退出配置程序即失效。

use std::collections::HashSet;
use std::sync::Mutex;

use zonedeck_common::config::Guard;
use zonedeck_common::{Config, Deck};
use zonedeck_platform::secret;

use crate::blocking;
use crate::paths::config_path;

/// 改动了没解锁的访问密码，保存被拒。界面据这个代号显示对应语言的文案。
pub(crate) const ERR_GUARD_LOCKED: &str = "guard_locked";
/// 所给内容做不成密码：为空、方式不认得，或按键数不合要求。
const ERR_GUARD_INVALID: &str = "guard_invalid";

/// 本进程内已经输对过的密码，记它们的哈希。
static UNLOCKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn remember_unlocked(guard: &Guard) {
    let mut unlocked = UNLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    if !unlocked.contains(&guard.hash) {
        unlocked.push(guard.hash.clone());
    }
}

fn unlocked_hashes() -> HashSet<String> {
    let unlocked = UNLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    unlocked.iter().cloned().collect()
}

/// 磁盘上此刻的配置。读不出来或已损坏时按没有密码处理，不把用户锁死。
pub(crate) fn config_on_disk() -> Config {
    Config::load(&config_path()).unwrap_or_default()
}

fn groups(config: &Config) -> impl Iterator<Item = &Deck> {
    config.decks.iter().chain(&config.sets)
}

/// 某个工作区或窗口组的访问密码；没有这一组或没设密码时为 `None`。
fn guard_of<'a>(config: &'a Config, id: &str) -> Option<&'a Guard> {
    groups(config).find(|g| g.id == id)?.guard.as_ref()
}

/// `next` 相对 `disk` 是否动了没解锁的密码：设了密码的组被删掉，或它的密码被去掉、改动。
/// `unlocked` 为已经输对过的密码的哈希。
pub(crate) fn breaks_guard(disk: &Config, next: &Config, unlocked: &HashSet<String>) -> bool {
    groups(disk)
        .filter_map(|g| g.guard.as_ref().map(|guard| (&g.id, guard)))
        .any(|(id, guard)| guard_of(next, id) != Some(guard) && !unlocked.contains(&guard.hash))
}

/// 这次保存要不要因访问密码而拒绝。
pub(crate) fn check_save(next: &Config) -> Result<(), String> {
    if breaks_guard(&config_on_disk(), next, &unlocked_hashes()) {
        zonedeck_platform::logging::warn("保存配置被拒：改动了访问密码，但没有先通过验证");
        return Err(ERR_GUARD_LOCKED.to_string());
    }
    Ok(())
}

/// 由明文生成一份访问密码；写进哪一组由界面决定，随自动保存落盘。
#[tauri::command]
pub async fn guard_create(method: String, steps: Vec<String>) -> Result<Guard, String> {
    blocking(move || secret::create(&method, &steps).ok_or_else(|| ERR_GUARD_INVALID.to_string()))
        .await
}

/// 输入是否与磁盘上那一组的访问密码相符；相符则本次运行期间放行对它的改动。
/// 那一组在磁盘上没设密码时没有可守的，直接算通过。
#[tauri::command]
pub async fn guard_verify(group_id: String, steps: Vec<String>) -> bool {
    blocking(move || {
        let config = config_on_disk();
        let Some(guard) = guard_of(&config, &group_id) else {
            return true;
        };
        let ok = secret::verify(guard, &steps);
        if ok {
            remember_unlocked(guard);
        }
        ok
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(hash: &str) -> Guard {
        Guard {
            method: "text".into(),
            salt: "00".into(),
            hash: hash.into(),
            rounds: 1,
            length: 0,
            prefixes: Vec::new(),
        }
    }

    fn group(id: &str, guard: Option<Guard>) -> Deck {
        Deck {
            id: id.into(),
            guard,
            ..Deck::default()
        }
    }

    fn config(decks: Vec<Deck>, sets: Vec<Deck>) -> Config {
        Config {
            decks,
            sets,
            ..Config::default()
        }
    }

    fn disk() -> Config {
        config(
            vec![group("a", None), group("b", Some(guard("B")))],
            vec![group("s", Some(guard("S")))],
        )
    }

    fn unlocked(hashes: &[&str]) -> HashSet<String> {
        hashes.iter().map(|h| h.to_string()).collect()
    }

    #[test]
    fn edits_that_leave_the_guards_alone_pass() {
        let mut next = disk();
        next.decks[1].name = "改名".into();
        next.decks.swap(0, 1);
        next.active_deck = "b".into();
        next.decks.push(group("c", Some(guard("C"))));
        assert!(!breaks_guard(&disk(), &next, &unlocked(&[])));
        // 给没设过密码的组设上密码，也不需要先解锁什么。
        next.decks[1].guard = Some(guard("A"));
        assert!(!breaks_guard(&disk(), &next, &unlocked(&[])));
    }

    #[test]
    fn removing_or_changing_a_guard_needs_the_password() {
        let mut cleared = disk();
        cleared.decks[1].guard = None;
        let mut changed = disk();
        changed.decks[1].guard = Some(guard("B2"));
        let mut weakened = disk();
        weakened.decks[1].guard.as_mut().unwrap().method = "keys".into();
        let mut deleted = disk();
        deleted.decks.remove(1);
        for next in [cleared, changed, weakened, deleted] {
            assert!(breaks_guard(&disk(), &next, &unlocked(&[])));
            assert!(
                breaks_guard(&disk(), &next, &unlocked(&["S"])),
                "别的组的密码不算"
            );
            assert!(!breaks_guard(&disk(), &next, &unlocked(&["B"])));
        }
    }

    #[test]
    fn window_groups_are_guarded_too() {
        let mut next = disk();
        next.sets.clear();
        assert!(breaks_guard(&disk(), &next, &unlocked(&["B"])));
        assert!(!breaks_guard(&disk(), &next, &unlocked(&["S"])));
    }

    /// 读不出来的配置按默认值算，里面没有密码，保存照常放行。
    #[test]
    fn a_missing_or_corrupt_config_never_locks_the_user_out() {
        assert!(!breaks_guard(&Config::default(), &disk(), &unlocked(&[])));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, "not json{{").unwrap();
        let broken = Config::load(&path).unwrap_or_default();
        assert!(!breaks_guard(&broken, &disk(), &unlocked(&[])));
    }

    #[test]
    fn a_verified_guard_stays_unlocked_for_this_run() {
        let g = guard("remembered-by-test");
        assert!(!unlocked_hashes().contains(&g.hash));
        remember_unlocked(&g);
        remember_unlocked(&g);
        assert!(unlocked_hashes().contains(&g.hash));
    }
}
