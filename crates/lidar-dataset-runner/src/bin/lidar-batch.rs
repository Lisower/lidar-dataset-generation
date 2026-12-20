use generation_core::presets::PresetStore;
use lidar_dataset_runner::dataset::pipeline::{Plan, generate};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let Some(root) = args.next() else {
        return Err("Укажите папку presets".into());
    };
    let Some(recipe) = args.next() else {
        return Err("Укажите рецепт или --catalog".into());
    };
    if recipe.as_os_str() == "--catalog" {
        let store = PresetStore::discover("terrains", &root);
        let entries: std::collections::BTreeMap<_, _> =
            store.presets.iter().map(|p| (&p.id, &p.name)).collect();
        println!("{}", serde_json::to_string(&entries)?);
        return Ok(());
    }
    let out = args.next().ok_or("Укажите новую папку для датасета")?;
    let cancel = Arc::new(AtomicBool::new(false));
    let plan: Plan = if recipe.as_os_str() == "-" {
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let mut command = String::new();
            if std::io::stdin().read_line(&mut command).is_ok() && command.trim() == "cancel" {
                flag.store(true, Ordering::Relaxed);
            }
        });
        serde_json::from_str(input.trim_start_matches('\u{feff}'))?
    } else {
        serde_json::from_slice(&std::fs::read(recipe)?)?
    };
    let result = generate(&root, &out, &plan, &cancel, |s| {
        println!("{}", serde_json::to_string(s).unwrap())
    })?;
    if result.cancelled {
        println!("{}", serde_json::to_string(&result)?);
    }
    Ok(())
}
