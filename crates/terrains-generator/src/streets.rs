use crate::{RoadCorridor, TerrainPreset, TerrainPresetData, preset::Settlement};
use bevy::math::Vec2;
use generation_core::Seed;
use landscapes_generator::Landscape;
use rand::RngExt;

/// Каждая ветка примыкает к существующей дороге. Отдельный поток
/// случайности сохраняет схему улиц при изменении состава растительности.
pub(crate) fn street_layout(
    data: &TerrainPresetData,
    seed: Seed,
    land: &Landscape,
) -> Vec<RoadCorridor> {
    let mut rng = seed.with_label("streets").rng();
    let width = data.placement.street_width;
    let road = |start, end, width| RoadCorridor { start, end, width };
    let mut roads = Vec::new();
    match data.placement.settlement {
        Settlement::None | Settlement::Cabin => {}
        Settlement::Grid | Settlement::Village => {
            let village = data.placement.settlement == Settlement::Village;
            let turn = if rng.random() { Vec2::Y } else { Vec2::X };
            let pos = |x, y| turn.rotate(Vec2::new(x, y));
            let dy = if village {
                rng.random_range(-15.0..15.0)
            } else {
                rng.random_range(-5.0..5.0)
            };
            let y = rng.random_range(-9.0..9.0);
            let main = road(
                pos(-50.0, y - dy),
                pos(50.0, y + dy),
                width * if village { 0.8 } else { 1.0 },
            );
            roads.push(main);
            // Крупному дому нужен свободный квартал шириной до 45 м.
            let large_blocks = matches!(
                TerrainPreset::from_name(&data.name),
                Some(TerrainPreset::ApartmentCity | TerrainPreset::SkyscraperCity)
            );
            let count = if large_blocks || rng.random_bool(0.5) {
                1
            } else {
                2
            };
            for i in 0..count {
                let x = if large_blocks {
                    rng.random_range(8.0..18.0) * if rng.random() { 1.0 } else { -1.0 }
                } else if count == 1 {
                    rng.random_range(-10.0..10.0)
                } else {
                    rng.random_range(13.0..23.0) * if i == 0 { -1.0 } else { 1.0 }
                };
                let joint = main.start.lerp(main.end, (x + 50.0) / 100.0);
                let side = if rng.random() { 1.0 } else { -1.0 };
                let offset = if village {
                    rng.random_range(-12.0..12.0)
                } else {
                    -dy * side
                };
                let end = pos(x + offset, 50.0 * side);
                let start = if village || (i > 0 && rng.random_bool(0.5)) {
                    joint
                } else {
                    pos(x - offset, -50.0 * side)
                };
                roads.push(road(start, end, width * if village { 0.62 } else { 0.9 }));
            }
        }
        Settlement::Airfield => {
            let y = rng.random_range(-27.0..-18.0);
            let apron = rng.random_range(3.0..9.0);
            let x = if rng.random() { 41.0 } else { -41.0 };
            roads.extend([
                road(Vec2::new(-48.0, y), Vec2::new(48.0, y), 20.0),
                road(Vec2::new(x, y + 10.0), Vec2::new(x, apron), width),
                road(Vec2::new(-44.0, apron), Vec2::new(44.0, apron), width),
            ]);
        }
        Settlement::Park => {
            let turn = Vec2::from_angle(rng.random_range(-0.4..0.4));
            let r = data.placement.clearing_radius.max(13.0) + width;
            for d in [turn, turn.perp(), -turn, -turn.perp()] {
                let p = d * r;
                roads.push(road(p - p.perp(), p + p.perp(), width));
                if r < 45.0 {
                    roads.push(road(p, d * 48.0, width));
                }
            }
        }
        Settlement::Coastal => {
            // Ось параллельна берегу, с отступом от самого глубокого залива.
            let hf = &land.heightfield;
            let mut wet_min = Vec2::splat(50.0);
            let mut wet_max = Vec2::splat(-50.0);
            for (i, j, xy) in hf.nodes() {
                if land.water.levels[hf.index(i, j)].is_some() {
                    wet_min = wet_min.min(xy);
                    wet_max = wet_max.max(xy);
                }
            }
            let (inland, edge) = [
                (Vec2::X, wet_max.x),
                (-Vec2::X, -wet_min.x),
                (Vec2::Y, wet_max.y),
                (-Vec2::Y, -wet_min.y),
            ]
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
            let offset = (edge + width * 0.5 + rng.random_range(11.0..18.0)).max(-15.0);
            if offset + width < 48.0 {
                let center = inland * offset;
                let axis = inland.perp();
                roads.push(road(center - axis * 50.0, center + axis * 50.0, width));
                let shift = axis * rng.random_range(-20.0..20.0);
                roads.push(road(center + shift, inland * 50.0 + shift, width * 0.8));
            }
        }
    }
    roads
}
