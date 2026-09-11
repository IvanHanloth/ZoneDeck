//! 工作区级字段清单与配置界面共用的 `deckScopeFields.json` 对账。

use std::collections::BTreeSet;
use std::path::PathBuf;

use zonedeck_common::config::DeckScope;

/// 配置界面登记的工作区级字段，按文件中的顺序。
fn ui_fields() -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/config/ui/src/lib/domain/deckScopeFields.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读取 {} 失败：{e}", path.display()));
    serde_json::from_str(&text).expect("deckScopeFields.json 应为字符串数组")
}

#[test]
fn ui_field_list_has_no_duplicates() {
    let fields = ui_fields();
    let unique: BTreeSet<&String> = fields.iter().collect();
    assert_eq!(
        unique.len(),
        fields.len(),
        "deckScopeFields.json 有重复字段"
    );
}

#[test]
fn deck_scope_matches_the_ui_field_list() {
    let value = serde_json::to_value(DeckScope::default()).unwrap();
    let backend: BTreeSet<String> = value
        .as_object()
        .expect("DeckScope 应序列化为对象")
        .keys()
        .cloned()
        .collect();
    let ui: BTreeSet<String> = ui_fields().into_iter().collect();
    assert_eq!(
        backend, ui,
        "deck_scope! 与 apps/config/ui/src/lib/domain/deckScopeFields.json 不一致，两边须同步修改"
    );
}
