//! Convierte las escenas de fábrica que ajustaste y guardaste en Veeet en los
//! valores de fábrica del código (`src/factory`). Las que no cambiaste quedan
//! como están.
//!
//! `cargo run --example factory`

use anyhow::{Context, Result};
use veeet::preset;
use veeet::visual::{VisualCfg, VisualPreset};

fn main() -> Result<()> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/factory");
    // Las de fábrica van primero y en el orden de los motores.
    let entries = preset::list(&preset::presets_dir());
    for (engine, entry) in VisualPreset::all().into_iter().zip(entries) {
        let mut saved = entry.preset.params;
        // La foto que hayas puesto es tuya: de fábrica sigue el logo.
        saved.image = VisualCfg::defaults_for(engine).image;
        if saved == VisualCfg::defaults_for(engine) {
            continue;
        }
        let path = format!("{dir}/{}.toml", engine.key());
        std::fs::write(&path, factory_text(&saved)?).with_context(|| path.clone())?;
        println!("{} -> {path}", engine.name());
    }
    Ok(())
}

/// Solo lo que usa el motor, con los decimales que hacen falta: `2.78` y no
/// `2.7799999713897705`.
fn factory_text(params: &VisualCfg) -> Result<String> {
    let mut table = toml::Table::try_from(params)?;
    table.retain(|key, _| params.preset.uses(key));
    for (_, value) in table.iter_mut() {
        if let toml::Value::Float(number) = value {
            *number = (*number as f32).to_string().parse()?;
        }
    }
    Ok(toml::to_string(&table)?)
}
