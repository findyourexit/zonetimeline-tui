//! Changes a config file's text in place, keeping its comments and layout.

use std::mem;

use anyhow::Result;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike};

use crate::config::FileConfig;

/// Rewrite `text` so that settings which differ between `old` and `new` take
/// their new value. Everything else is left exactly as the user wrote it.
pub(crate) fn apply_changes(text: &str, old: &FileConfig, new: &FileConfig) -> Result<String> {
    apply(text.parse()?, &to_table(old)?, &to_table(new)?)
}

/// Rewrite a version 1 file as `new`, keeping comments on whatever still exists.
pub(crate) fn convert_version_1(text: &str, new: &FileConfig) -> Result<String> {
    let mut document: DocumentMut = text.parse()?;
    for (section, keys) in [
        ("general", &["zones", "zone", "ordered_zones", "nhours"][..]),
        ("overlap", &["work_hours"][..]),
    ] {
        if let Some(table) = document.get_mut(section).and_then(Item::as_table_like_mut) {
            for key in keys {
                table.remove(key);
            }
        }
    }
    // The version goes above the first section, so set it apart from any header.
    let mut version = toml_edit::value(i64::from(new.version));
    if let Some(value) = version.as_value_mut()
        && !text.starts_with('\n')
    {
        value.decor_mut().set_suffix("\n");
    }
    document.insert("version", version);

    let mut old = Table::new();
    old.insert("version", toml_edit::value(i64::from(new.version)));
    apply(document, &old, &to_table(new)?)
}

fn to_table(file: &FileConfig) -> Result<Table> {
    let document: DocumentMut = toml::to_string_pretty(file)?.parse()?;
    Ok(document.into_table())
}

fn apply(mut document: DocumentMut, old: &Table, new: &Table) -> Result<String> {
    let orphans = merge(document.as_table_mut(), old, new);
    if !orphans.is_empty() {
        let trailing = document.trailing().as_str().unwrap_or_default();
        document.set_trailing(orphans + trailing);
    }
    Ok(document.to_string())
}

/// Carry the differences between `old` and `new` over to `target`. Returns
/// comments left without a place to sit above.
fn merge(target: &mut dyn TableLike, old: &Table, new: &Table) -> String {
    let mut orphans = String::new();
    for (key, _) in old {
        if !new.contains_key(key) {
            target.remove(key);
        }
    }
    for (key, item) in new {
        let before = old.get(key);
        if before.is_some_and(|before| before.to_string() == item.to_string()) {
            continue;
        }
        if key == "places" {
            let slot = target.entry(key).or_insert(Item::None);
            let existing = mem::take(slot).into_array_of_tables().unwrap_or_default();
            let (places, left_over) = merge_places(existing, before, item);
            orphans = left_over;
            if places.is_empty() {
                target.remove(key);
            } else {
                *slot = Item::ArrayOfTables(places);
            }
            continue;
        }
        match (target.get_mut(key), item) {
            (Some(existing), Item::Table(table)) if existing.is_table_like() => {
                if let Some(existing) = existing.as_table_like_mut() {
                    let empty = Table::new();
                    merge(
                        existing,
                        before.and_then(Item::as_table).unwrap_or(&empty),
                        table,
                    );
                }
            }
            (Some(Item::Value(existing)), Item::Value(value)) => {
                let decor = existing.decor().clone();
                *existing = value.clone();
                *existing.decor_mut() = decor;
            }
            (_, Item::Table(table)) => {
                target.insert(key, Item::Table(unplaced(table.clone())));
            }
            (_, item) => {
                target.insert(key, item.clone());
            }
        }
    }
    orphans
}

/// Rebuild `[[places]]` in the new order, reusing the tables already in the file.
fn merge_places(
    existing: ArrayOfTables,
    old: Option<&Item>,
    new: &Item,
) -> (ArrayOfTables, String) {
    let old: Vec<&Table> = places(old).collect();
    let kept = |table: &Table| places(Some(new)).any(|place| same_place(place, table));

    // A comment set apart by a blank line heads a group of places, so it stays
    // when the place under it goes.
    let mut tables: Vec<Table> = Vec::with_capacity(existing.len());
    let mut heading = String::new();
    for mut table in existing {
        let prefix = table.decor().prefix().and_then(|p| p.as_str());
        let prefix = prefix.unwrap_or_default();
        if kept(&table) {
            let prefix = mem::take(&mut heading) + prefix;
            table.decor_mut().set_prefix(prefix);
            tables.push(table);
        } else if let Some((above, _)) = prefix.rsplit_once("\n\n")
            && above.contains('#')
        {
            heading.push_str(above);
            heading.push('\n');
        }
    }

    let mut merged = ArrayOfTables::new();
    for place in places(Some(new)) {
        let table = match tables.iter().position(|table| same_place(table, place)) {
            Some(index) => {
                let mut table = tables.remove(index);
                let empty = Table::new();
                let before = old.iter().find(|old| same_place(old, place));
                merge(&mut table, before.copied().unwrap_or(&empty), place);
                table
            }
            None => place.clone(),
        };
        merged.push(unplaced(table));
    }
    (merged, heading)
}

fn places(item: Option<&Item>) -> impl Iterator<Item = &Table> {
    item.and_then(Item::as_array_of_tables)
        .into_iter()
        .flatten()
}

fn same_place(a: &Table, b: &Table) -> bool {
    let text = |table: &Table, key| Some(table.get(key)?.as_str()?.trim().to_string());
    text(a, "zone") == text(b, "zone") && text(a, "name") == text(b, "name")
}

/// Forget where `table` was parsed, so it is written after the one before it.
fn unplaced(mut table: Table) -> Table {
    table.set_position(None);
    table
}
