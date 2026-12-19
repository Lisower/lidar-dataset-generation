//! Батч-цикл: сцены, прогресс, отмена, отчёт.
//!
//! Цикл не знает про Tauri: прогресс отдаётся колбэком, отмена — флагом
//! `AtomicBool`. Поэтому его поведение (включая отмену посреди записи и
//! накопление ошибок сцен) проверяется обычным тестом.
//!
//! Ошибка одной сцены не роняет запуск: сцена попадает в `errors` отчёта, а
//! цикл идёт дальше. `run.json` пишется всегда — и при отмене, и когда упали
//! все сцены, иначе каталог выглядел бы как «ничего не происходило».

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::catalog::Catalog;
use super::export::{write_run_report, write_scene};
use super::recipe::Recipe;
use super::stats::{ProgressEvent, RunReport, SceneError, Totals};

/// Параметры запуска батча.
pub struct BatchOptions {
    /// Каталог вывода.
    pub output_dir: PathBuf,
    /// Идентификатор запуска (для событий и отчёта).
    pub job_id: String,
    /// Флаг отмены: выставляется извне, цикл читает его перед каждой сценой.
    pub cancel: Arc<AtomicBool>,
}

/// Выполнить батч по рецепту и вернуть отчёт.
///
/// `on_progress` вызывается после каждой успешно записанной сцены; из него
/// разрешено выставлять флаг отмены (так тест проверяет прерывание).
pub fn run_batch(
    catalog: &Catalog,
    recipe: &Recipe,
    options: &BatchOptions,
    on_progress: &mut dyn FnMut(&ProgressEvent),
) -> RunReport {
    let started = Instant::now();
    let mut scenes = Vec::new();
    let mut errors = Vec::new();
    let mut totals = Totals::default();
    let mut cancelled = false;

    let mut cache = None;
    for index in 0..recipe.scenes {
        if options.cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        let scene_started = Instant::now();
        let built = super::scan::generate(catalog, recipe, index, &mut cache).and_then(|(cloud, stats)| {
            let bytes = write_scene(&options.output_dir, &cloud, &stats)?;
            Ok((stats, bytes))
        });

        match built {
            Ok((stats, bytes)) => {
                let elapsed_ms = scene_started.elapsed().as_millis() as u64;
                let mut stats = stats;
                stats.elapsed_ms = elapsed_ms;
                stats.bytes = bytes;
                let paths = super::export::scene_paths(&options.output_dir, index);
                stats.file = paths
                    .xyz
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();

                totals.add(&stats);
                let event = ProgressEvent {
                    job_id: options.job_id.clone(),
                    scenes_done: totals.scenes,
                    scenes_total: recipe.scenes,
                    points_total: totals.points,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    last: stats.clone(),
                };
                scenes.push(stats);
                on_progress(&event);
            }
            Err(error) => {
                errors.push(SceneError {
                    index,
                    message: error.to_string(),
                });
            }
        }
    }

    if recipe.scan.is_some() {
        for scene in &scenes {
            if let Some(scan) = &scene.scan {
                *totals.presets.entry(format!("terrains/{}", scan.terrain)).or_default() += 1;
            }
        }
    } else if totals.scenes > 0 {
        totals.presets.insert(format!("landscapes/{}", recipe.landscape), totals.scenes);
        for kind in super::recipe::ElementKind::ALL {
            if let Some(spec) = super::scene::element(recipe, kind) {
                let key = format!("{}/{}", kind.category(), spec.preset_id);
                *totals.presets.entry(key).or_default() += totals.objects[kind.key()].placed;
            }
        }
    }
    totals.elapsed_ms = started.elapsed().as_millis() as u64;

    let report = RunReport {
        job_id: options.job_id.clone(),
        output_dir: options.output_dir.to_string_lossy().into_owned(),
        recipe: recipe.clone(),
        resolved: resolved_presets(catalog, recipe),
        split: super::stats::DatasetSplit::from_scenes(&scenes, recipe.seed),
        scenes,
        totals,
        errors,
        cancelled,
    };

    if let Err(error) = write_run_report(&options.output_dir, &report) {
        eprintln!("не удалось записать run.json: {error}");
    }

    report
}

/// Разрешённые имена пресетов рецепта: id → `"категория/имя"`.
///
/// Имя берётся из каталога, чтобы датасет читался без доступа к нему. Если
/// пресета в каталоге уже нет, остаётся id — отчёт не теряет запись из-за
/// одного отсутствующего имени.
fn resolved_presets(catalog: &Catalog, recipe: &Recipe) -> std::collections::BTreeMap<String, String> {
    let mut resolved = std::collections::BTreeMap::new();
    let mut insert = |category: &str, id: &str| {
        if id.is_empty() {
            return;
        }
        let name = catalog
            .category(category)
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.to_string());
        resolved.insert(id.to_string(), format!("{category}/{name}"));
    };

    if let Some(scan) = &recipe.scan {
        for id in scan.weights.keys() {
            insert("terrains", id);
        }
        return resolved;
    }
    insert("landscapes", &recipe.landscape);
    for element in &recipe.elements {
        insert(element.kind.category(), &element.preset_id);
    }
    resolved
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use super::*;
    use crate::dataset::catalog::load_catalog;
    use crate::dataset::recipe::{ElementKind, ElementSpec};
    use crate::dataset::test_support::repo_presets;

    fn target_dir(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(name)
    }

    fn tiny_recipe(scenes: u32) -> Recipe {
        Recipe {
            scenes,
            seed: 123,
            landscape: "plain".into(),
            scan: None,
            max_slope_deg: 30.0,
            elements: vec![ElementSpec {
                kind: ElementKind::Grass,
                preset_id: "sparse-grass".into(),
                count: 4,
            }],
        }
    }

    fn options(dir: PathBuf, job_id: &str) -> BatchOptions {
        BatchOptions {
            output_dir: dir,
            job_id: job_id.to_string(),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn batch_writes_files_and_reports_progress() {
        let dir = target_dir("dataset-job-tests");
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = load_catalog(&repo_presets());
        let mut seen = Vec::new();
        let report = run_batch(&catalog, &tiny_recipe(2), &options(dir.clone(), "test"), &mut |e| {
            seen.push((e.scenes_done, e.points_total))
        });
        assert_eq!(seen.len(), 2);
        assert_eq!(report.split.train.len(), 1);
        assert_eq!(report.split.validation.len(), 1);
        assert_ne!(report.split.train, report.split.validation);
        assert!(seen[1].0 == 2 && seen[1].1 >= seen[0].1);
        assert_eq!(report.scenes.len(), 2);
        assert!(
            dir.join("scene-0000.xyz").is_file() && dir.join("scene-0001.xyz").is_file(),
            "обе сцены должны быть записаны"
        );
        let run_json = std::fs::read_to_string(dir.join("run.json")).unwrap();
        assert!(run_json.contains("\"recipe\""));
        assert!(dir.join("scene-0001.stats.json").is_file());
        assert!(!report.cancelled);
        assert_eq!(report.totals.scenes, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_after_first_scene_keeps_only_finished_files() {
        let dir = target_dir("dataset-job-cancel-mid");
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = load_catalog(&repo_presets());
        let flag = Arc::new(AtomicBool::new(false));
        let flag_in_cb = flag.clone();
        let report = run_batch(
            &catalog,
            &tiny_recipe(3),
            &BatchOptions {
                output_dir: dir.clone(),
                job_id: "mid".into(),
                cancel: flag.clone(),
            },
            &mut |_| flag_in_cb.store(true, Ordering::Relaxed),
        );
        assert!(report.cancelled);
        assert_eq!(report.split.train, ["scene-0000.xyz"]);
        assert!(report.split.validation.is_empty());
        assert_eq!(report.scenes.len(), 1);
        assert!(dir.join("scene-0000.xyz").is_file());
        assert!(!dir.join("scene-0001.xyz").exists() && !dir.join("scene-0002.xyz").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failing_scenes_are_collected_and_run_json_still_written() {
        let dir = target_dir("dataset-job-fail");
        let _ = std::fs::remove_dir_all(&dir);
        let mut catalog = load_catalog(&repo_presets());
        catalog.landscapes.clear();
        let report = run_batch(&catalog, &tiny_recipe(2), &options(dir.clone(), "fail"), &mut |_| {});
        assert_eq!(report.errors.len(), 2);
        assert!(report.scenes.is_empty());
        assert!(report.split.train.is_empty() && report.split.validation.is_empty());
        assert!(!report.cancelled);
        assert!(dir.join("run.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progress_counters_are_monotonic() {
        let dir = target_dir("dataset-job-progress");
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = load_catalog(&repo_presets());
        let mut points = Vec::new();
        run_batch(&catalog, &tiny_recipe(3), &options(dir.clone(), "p"), &mut |e| {
            points.push(e.points_total)
        });
        assert_eq!(points.len(), 3);
        assert!(points.windows(2).all(|w| w[1] >= w[0]), "{points:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn demo_recipe_writes_two_scenes_with_expected_classes() {
        use generation_core::PointClass;

        let dir = target_dir("dataset-job-demo");
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = load_catalog(&repo_presets());
        let recipe = Recipe {
            scenes: 2,
            seed: 42,
            landscape: "plain".into(),
            scan: None,
            max_slope_deg: 25.0,
            elements: vec![
                ElementSpec {
                    kind: ElementKind::Building,
                    preset_id: "rectangular".into(),
                    count: 2,
                },
                ElementSpec {
                    kind: ElementKind::Tree,
                    preset_id: "deciduous-tree".into(),
                    count: 5,
                },
                ElementSpec {
                    kind: ElementKind::Grass,
                    preset_id: "tall-grass".into(),
                    count: 20,
                },
            ],
        };

        let report = run_batch(&catalog, &recipe, &options(dir.clone(), "demo"), &mut |_| {});
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.scenes.len(), 2);
        assert_eq!(report.totals.presets["landscapes/plain"], 2);
        assert_eq!(report.totals.objects["building"].requested, 4);
        let placed: u32 = report.scenes.iter().map(|s| s.objects["building"].placed).sum();
        assert_eq!(report.totals.presets["buildings/rectangular"], placed);
        assert_eq!(report.totals.objects["building"].placed, placed);
        for index in [0u32, 1] {
            assert!(dir.join(format!("scene-{index:04}.xyz")).is_file());
            assert!(dir.join(format!("scene-{index:04}.stats.json")).is_file());
        }
        assert!(dir.join("run.json").is_file());

        for scene in &report.scenes {
            for class in [PointClass::Ground, PointClass::Building, PointClass::Vegetation] {
                assert!(
                    scene.by_class.get(&class.code()).copied().unwrap_or(0) > 0,
                    "сцена {}: нет точек класса {}",
                    scene.index,
                    class.label()
                );
            }
            assert!(scene.objects["building"].placed > 0);
            assert!(scene.objects["tree"].placed > 0);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_run_writes_parseable_xyz_with_all_four_classes() {
        use generation_core::PointClass;

        let dir = target_dir("dataset-job-integration");
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = load_catalog(&repo_presets());
        let recipe = Recipe {
            scenes: 1,
            seed: 12648430,
            landscape: "river".into(),
            scan: None,
            max_slope_deg: 30.0,
            elements: vec![
                ElementSpec {
                    kind: ElementKind::Building,
                    preset_id: "rectangular".into(),
                    count: 1,
                },
                ElementSpec {
                    kind: ElementKind::Tree,
                    preset_id: "deciduous-tree".into(),
                    count: 1,
                },
                ElementSpec {
                    kind: ElementKind::Bush,
                    preset_id: "bush".into(),
                    count: 1,
                },
                ElementSpec {
                    kind: ElementKind::Grass,
                    preset_id: "tall-grass".into(),
                    count: 4,
                },
            ],
        };

        let mut progress = 0u32;
        let report = run_batch(&catalog, &recipe, &options(dir.clone(), "integration"), &mut |_| {
            progress += 1
        });
        assert_eq!(progress, 1);
        assert_eq!(report.scenes.len(), 1);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let text = std::fs::read_to_string(dir.join("scene-0000.xyz")).unwrap();
        let mut classes = std::collections::BTreeSet::new();
        let mut parsed = 0usize;
        for line in text.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(fields.len(), 4, "строка не в формате `класс x y z`: {line}");
            classes.insert(fields[0].parse::<u8>().unwrap());
            let x: f32 = fields[1].parse().unwrap();
            let y: f32 = fields[2].parse().unwrap();
            assert!(x.abs() <= 60.0 && y.abs() <= 60.0, "точка вне карты: {line}");
            parsed += 1;
        }
        assert_eq!(parsed as u64, report.scenes[0].points);
        for class in [
            PointClass::Ground,
            PointClass::Building,
            PointClass::Vegetation,
        ] {
            assert!(classes.contains(&class.code()), "нет класса {}", class.label());
        }
        assert!(classes.contains(&PointClass::Water.code()), "нет класса water");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
