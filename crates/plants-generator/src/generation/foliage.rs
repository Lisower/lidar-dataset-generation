//! Крона растения: листья, навешиваемые на скелет веток.
//!
//! Строит крону по правилам [`FoliageConfig`]: `Leafy` + `Terminal` — плоские
//! листья-ромбики на концах терминальных веток (дерево, куст).
//!
//! Результат — набор полигонов (для визуального меша) и позиций облака точек
//! в локальной системе координат растения.

use bevy::math::Vec3;

use rand::RngExt;
use rand::rngs::StdRng;

use generation_core::geometry::Polygon;

use super::config::{FoliageConfig, FoliagePlacement, PlantConfig, PlantPreset};
use super::skeleton::is_terminal;
use super::skeleton::PlantSkeleton;
use super::skeleton::SkeletonSegment;

/// Результат построения кроны.
#[derive(Debug, Clone, Default)]
pub struct Foliage {
    /// Полигоны листьев/игл (локальные координаты растения).
    pub faces: Vec<Polygon>,
    /// Позиции облака точек кроны.
    pub cloud: Vec<Vec3>,
    /// Число листьев/игл.
    pub count: usize,
}

/// Построить крону растения из скелета (детерминированно от seed).
pub fn build_foliage(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    if config.preset == PlantPreset::Baobab {
        build_baobab_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Willow {
        build_willow_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Poplar {
        build_poplar_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Birch {
        build_birch_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Oak {
        build_oak_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Spruce {
        build_spruce_needles(skeleton, config)
    } else if config.preset == PlantPreset::Juniper {
        build_juniper_needles(skeleton, config)
    } else if config.preset == PlantPreset::Yucca {
    build_yucca_leaves(skeleton, config)
    } else if config.preset == PlantPreset::Agave {
        build_agave_leaves(skeleton, config)
    } else if config.preset == PlantPreset::CactusSmall {
    let mut foliage = build_cactus_needles(skeleton, config);
    let flower = build_cactus_flower(skeleton, config);

    foliage.faces.extend(flower.faces);
    foliage.cloud.extend(flower.cloud);
    foliage.count += flower.count;

    foliage 
    } else {
        build_leafy(skeleton, config)
    }
}

/// Разреженные группы листьев на наружных веточках баобаба.
fn build_baobab_leaves(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("baobab_leaves_v1").rng();
    let cfg = &config.foliage;
    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];
        if to.level < 3 { continue; }
        let axis = to.position - from.position;
        let length = axis.length();
        if length < 0.01 { continue; }
        let dir = axis / length;
        let side0 = dir.cross(Vec3::Z).normalize_or_zero();
        let side0 = if side0.length_squared() < 0.01 { Vec3::X } else { side0 };
        let pitch = dir.cross(side0).normalize_or_zero();
        for i in 0..4usize {
            if rng.random_range(0.0_f32..1.0_f32) < 0.22 { continue; }
            let t = (i as f32 + 0.5) / 4.0;
            let center = from.position + axis*t;
            let angle = rng.random_range(0.0_f32..std::f32::consts::TAU);
            let side = side0*angle.cos() + pitch*angle.sin();
            let outward = (side*0.75 + dir*0.25 + Vec3::Z*0.25).normalize_or_zero();
            let tangent = outward.cross(dir).normalize_or_zero();
            let tangent = if tangent.length_squared() < 0.01 { side0 } else { tangent };
            let len = cfg.length * rng.random_range(0.85_f32..=1.25_f32);
            let wid = cfg.width * rng.random_range(0.75_f32..=1.15_f32);
            let base = center + side * rng.random_range(0.08_f32..=0.22_f32);
            let [a,b,c,d] = on_ground([
                base + outward*len,
                base + tangent*wid*0.5,
                base - outward*len*0.3,
                base - tangent*wid*0.5,
            ]);
            foliage.faces.push(Polygon::quad(a,b,c,d));
            foliage.cloud.push(base);
            foliage.count += 1;
        }
    }
    foliage
}

/// Листва берёзы: небольшие зелёные пластинки вдоль тонких веточек,
/// а не только на их конечных точках.
fn build_birch_leaves(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("birch_leaves_v5").rng();
    let cfg = &config.foliage;
    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];
        if to.level < 3 { continue; }
        let branch = to.position - from.position;
        let length = branch.length();
        if length < 0.005 { continue; }
        let dir = branch / length;
        let side0 = dir.cross(Vec3::Z).normalize_or_zero();
        let side0 = if side0.length_squared() < 0.01 { Vec3::X } else { side0 };
        let pitch0 = dir.cross(side0).normalize_or_zero();
        // Мелкие ветви облиственны по длине; у каждой 2–3 листа.
        let count = if to.level >= 6 { 3 } else { 2 };
        for i in 0..count {
            let t = (i as f32 + rng.random_range(0.2_f32..=0.8_f32)) / count as f32;
            let center = from.position + branch * t;
            let angle = rng.random_range(0.0_f32..std::f32::consts::TAU);
            let side = side0 * angle.cos() + pitch0 * angle.sin();
            let normal = pitch0 * angle.cos() - side0 * angle.sin();
            let outward = (dir * 0.35 + normal * 0.85 + Vec3::Z * 0.22).normalize_or_zero();
            let len = cfg.length * rng.random_range(1.15_f32..=1.55_f32);
            let wid = cfg.width * rng.random_range(1.20_f32..=1.60_f32);
            let shift = side * rng.random_range(0.02_f32..=0.09_f32);
            let base = center + shift;
            let [a,b,c,d] = on_ground([
                base + outward * len,
                base + side * wid * 0.5,
                base - outward * len * 0.28,
                base - side * wid * 0.5,
            ]);
            foliage.faces.push(Polygon::quad(a,b,c,d));
            foliage.cloud.push(base);
            foliage.count += 1;
        }
    }
    foliage
}

/// Плотная листва пирамидального тополя на восходящих побегах.
/// Изменения локальны для Poplar: остальные растения не затрагиваются.
fn build_poplar_leaves(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("poplar_leaves_reference_v7").rng();
    let cfg = &config.foliage;

    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];
        if to.level < 2 {
            continue;
        }
        let branch = to.position - from.position;
        let length = branch.length();
        if length < 0.005 {
            continue;
        }
        let dir = branch / length;
        let candidate = dir.cross(Vec3::Z).normalize_or_zero();
        let side0 = if candidate.length_squared() < 0.01 {
            Vec3::X
        } else {
            candidate
        };
        let pitch0 = dir.cross(side0).normalize_or_zero();

        // Листья идут по всей длине побегов, а не кучками на концах.
        // Увеличение умеренное, чтобы не перегружать визуальный меш.
        // Листва небольшими разнесёнными группами; сохраняем просветы.
        let count = if to.level >= 4 { 4usize } else { 2usize };
        for i in 0..count {
            let t = (i as f32 + rng.random_range(0.15_f32..=0.85_f32))
                / count as f32;
            let center = from.position + branch * t;
            // Меньше листвы на самой верхушке, без круглой «шапки».
            if center.z > 0.90 * skeleton.height && i % 2 == 0 { continue; }
            let angle = (i as f32 * 2.3999632
                + rng.random_range(-0.35_f32..=0.35_f32))
                % std::f32::consts::TAU;
            let side = side0 * angle.cos() + pitch0 * angle.sin();
            let normal = pitch0 * angle.cos() - side0 * angle.sin();
            let outward = (dir * 0.24 + normal * 0.78 + Vec3::Z * 0.18)
                .normalize_or_zero();

            // Умеренный размер листьев: плотная, но не сплошная крона.
            let len = cfg.length * rng.random_range(0.62_f32..=0.90_f32);
            let wid = cfg.width * rng.random_range(0.62_f32..=0.90_f32);
            let offset = rng.random_range(0.03_f32..=0.12_f32);
            let base = center + side * offset
                + dir * rng.random_range(-0.04_f32..=0.04_f32);
            let [a, b, c, d] = on_ground([
                base + outward * len,
                base + side * wid * 0.5,
                base - outward * len * 0.30,
                base - side * wid * 0.5,
            ]);
            foliage.faces.push(Polygon::quad(a, b, c, d));
            // Одна точка на лист сохраняет читаемую структуру кроны.
            foliage.cloud.push(base);
            foliage.count += 1;
        }
    }
    foliage
}


/// Плотная крона дуба.
///
/// Листва располагается не только на самых концах ветвей,
/// а вдоль тонких ветвей верхней части скелета.
/// Толстые основные ветви и ствол остаются хорошо видимыми.
fn build_oak_leaves(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("oak_leaves").rng();
    let cfg = &config.foliage;

    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];

        // На ствол и крупные скелетные ветви листья не ставим.
        // Листва начинается только на более мелком ветвлении.
        if to.level < 3 {
            continue;
        }

        let branch = to.position - from.position;
        let length = branch.length();

        if length <= 0.001 {
            continue;
        }

        let dir = branch.normalize();

        // Чем тоньше ветвь, тем плотнее на ней листва.
        // На промежуточных ветвях оставляем немного зелени,
        // а концы кроны заполняем значительно плотнее.
        let density = if to.level >= 5 {
            0.08_f32
        } else if to.level == 4 {
            0.11_f32
        } else {
            0.11_f32
        };

        let anchors =
            ((length / density).ceil() as usize).clamp(1, 8);

        for anchor_index in 0..anchors {
            let t =
                (anchor_index as f32 + 0.5) / anchors as f32;

            let center = from.position + branch * t;

            // Строим локальный базис вокруг ветви.
            let side0 = dir.cross(Vec3::Z).normalize_or_zero();

            let side0 = if side0 == Vec3::ZERO {
                Vec3::X
            } else {
                side0
            };

            let pitch =
                dir.cross(side0).normalize_or_zero();

            // На молодых веточках формируем небольшие группы листьев.
            let leaves_here = if to.level >= 5 {
                5usize
            } else if to.level == 4 {
                12usize
            } else {
                10usize
            };

            for leaf_index in 0..leaves_here {
                let angle =
                    leaf_index as f32
                        * std::f32::consts::TAU
                        / leaves_here as f32
                        + rng.random_range(-0.45_f32..=0.45_f32);

                let radial =
                    side0 * angle.cos()
                        + pitch * angle.sin();

                // Листья немного отнесены от самой ветки,
                // поэтому образуют объёмные зелёные массы.
                let offset =
                    rng.random_range(0.20_f32..=0.75_f32);

                let along =
                    rng.random_range(-0.85_f32..=0.85_f32);

                let center =
                    center
                        + radial * offset
                        + dir * along;

                let outward =
                    (
                        radial * 0.70
                            + dir * rng.random_range(0.15_f32..=0.40_f32)
                            + Vec3::Z * rng.random_range(-0.10_f32..=0.25_f32)
                    )
                    .normalize_or_zero();

                let leaf_length =
                    cfg.length
                        * rng.random_range(0.85_f32..=1.15_f32);

                let leaf_width =
                    cfg.width
                        * rng.random_range(0.85_f32..=1.15_f32);

                let tangent =
                    outward.cross(dir).normalize_or_zero();

                let tangent = if tangent == Vec3::ZERO {
                    side0
                } else {
                    tangent
                };

                let c0 =
                    center + outward * leaf_length;

                let c1 =
                    center + tangent * leaf_width * 0.5;

                let c2 =
                    center - outward * leaf_length * 0.30;

                let c3 =
                    center - tangent * leaf_width * 0.5;

                let [c0, c1, c2, c3] =
                    on_ground([c0, c1, c2, c3]);

                foliage.faces.push(
                    Polygon::quad(c0, c1, c2, c3),
                );

                foliage.cloud.push(c0);
                foliage.cloud.push(center);

                foliage.count += 1;
            }
        }
    }

    foliage
}

/// Хвоя ели.
///
/// Иглы располагаются вдоль ветвей, а не только на их концах.
/// Это создаёт плотную хвойную крону по всей длине еловых лап.
fn build_spruce_needles(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut rng = config.seed.with_label("spruce_needles").rng();
    //let cfg = &config.foliage;

    let mut foliage = Foliage::default();

    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];

        // Ствол не покрываем хвоей.
        // Основные и боковые ветви ели начинаются с level >= 1.
        if to.level == 0 || (to.branch_id == 0 && to.level <= 15) {
            continue;
        }

        let branch = to.position - from.position;
        let length = branch.length();

        if length <= 0.001 {
            continue;
        }

        let dir = branch.normalize();

        // Чем длиннее сегмент, тем больше точек с хвоей.
        let anchors =
            ((length / 0.12).ceil() as usize).clamp(4, 30);

        for anchor_index in 0..anchors {
            let t =
                (anchor_index as f32 + 0.5) / anchors as f32;

            let center = from.position + branch * t;

            // Несколько игл вокруг каждой точки ветви.
            for needle_index in 0..10 {
                let angle =
                    needle_index as f32
                        * std::f32::consts::TAU
                        / 10.0
                        + rng.random_range(-0.25..=0.25);

                let up = Vec3::Z;
                let side0 = dir.cross(up).normalize_or_zero();

                let side0 = if side0 == Vec3::ZERO {
                    Vec3::X
                } else {
                    side0
                };

                let pitch =
                    dir.cross(side0).normalize_or_zero();

                let radial =
                    side0 * angle.cos()
                        + pitch * angle.sin();

                // Игла немного направлена наружу и вперёд.
                let needle_dir =
                    (radial * 0.85 + dir * 0.25)
                        .normalize_or_zero();

                let needle_length =
                    rng.random_range(0.14..=0.20);

                let needle_width = 0.028;

                // Немного отодвигаем иглу от центральной оси ветки.
                // Так хвоя образует объём вокруг еловой лапы,
                // а коричневая ветка меньше просматривается.
                let foliage_radius =
                    rng.random_range(0.015..=0.045);

                let needle_center =
                    center + radial * foliage_radius;

                let tip =
                    needle_center + needle_dir * needle_length;

                let c0 = tip;
                let c1 =
                    needle_center + side0 * needle_width;
                let c2 =
                    needle_center
                        - needle_dir * needle_length * 0.15;
                let c3 =
                    needle_center - side0 * needle_width;

                let [c0, c1, c2, c3] =
                    on_ground([c0, c1, c2, c3]);

                foliage.faces.push(Polygon::quad(
                    c0, c1, c2, c3,
                ));

                foliage.cloud.push(c0);
                foliage.cloud.push(needle_center);

                foliage.count += 1;
            }
        }
    }

    foliage
}

/// Хвоя можжевельника.
///
/// Короткие густые иглы располагаются по всей длине ветвей,
/// формируя плотную объёмную крону и скрывая большую часть скелета.
fn build_juniper_needles(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut rng = config.seed.with_label("juniper_needles").rng();
    let mut foliage = Foliage::default();

    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];

        let branch = to.position - from.position;
        let length = branch.length();

        if length <= 0.001 {
            continue;
        }

        let dir = branch.normalize();

        // Расставляем точки с хвоей достаточно часто по всей ветке.
        // На длинных основных побегах их больше, на коротких — меньше.
        let anchors = ((length / 0.035).ceil() as usize).clamp(4, 40);

        for anchor_index in 0..anchors {
            let t =
                (anchor_index as f32 + 0.5) / anchors as f32;

            let center = from.position + branch * t;

            // Строим базис вокруг направления ветки.
            let up = Vec3::Z;
            let side0 = dir.cross(up).normalize_or_zero();

            let side0 = if side0 == Vec3::ZERO {
                Vec3::X
            } else {
                side0
            };

            let pitch =
                dir.cross(side0).normalize_or_zero();

            // Несколько коротких игл вокруг каждой точки ветви.
            for needle_index in 0..8 {
                let angle =
                    needle_index as f32
                        * std::f32::consts::TAU
                        / 8.0
                        + rng.random_range(-0.30_f32..=0.30_f32);

                let radial =
                    side0 * angle.cos()
                        + pitch * angle.sin();

                // Игла смотрит преимущественно наружу,
                // но немного направлена вдоль самой ветви.
                let needle_dir =
                    (radial * 0.90 + dir * 0.20)
                        .normalize_or_zero();

                // Короткая мелкая хвоя можжевельника.
                let needle_length =
                    rng.random_range(0.07_f32..=0.11_f32);

                let needle_width =
                    rng.random_range(0.012_f32..=0.020_f32);

                // Немного отодвигаем хвою от оси ветки,
                // чтобы зелень образовывала объёмный слой.
                let foliage_radius =
                    rng.random_range(0.015_f32..=0.045_f32);

                let needle_center =
                    center + radial * foliage_radius;

                let tip =
                    needle_center + needle_dir * needle_length;

                let c0 = tip;
                let c1 =
                    needle_center + side0 * needle_width;
                let c2 =
                    needle_center
                        - needle_dir * needle_length * 0.18;
                let c3 =
                    needle_center - side0 * needle_width;

                let [c0, c1, c2, c3] =
                    on_ground([c0, c1, c2, c3]);

                foliage.faces.push(Polygon::quad(
                    c0, c1, c2, c3,
                ));

                // Две точки на каждую иглу дают достаточно плотное
                // облако без чрезмерного увеличения его размера.
                foliage.cloud.push(c0);
                foliage.cloud.push(needle_center);

                foliage.count += 1;
            }
        }
    }

    foliage
}

/// Один небольшой цветок на верхушке бокового побега маленького кактуса.
pub(super) fn build_cactus_flower(
    skeleton: &PlantSkeleton,
    _config: &PlantConfig,
) -> Foliage {
    let mut foliage = Foliage::default();

    if skeleton.segments.is_empty() {
        return foliage;
    }

    // Выбираем один из боковых побегов:
    // не самый высокий центральный и не самый маленький.
    let mut tips: Vec<Vec3> = skeleton
        .segments
        .iter()
        .map(|segment| skeleton.points[segment.to].position)
        .collect();

    tips.sort_by(|a, b| {
        b.z.partial_cmp(&a.z)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let Some(tip) = tips.get(2).copied() else {
        return foliage;
    };

    // Цветок располагается немного выше округлой макушки кактуса.
    let center = tip - Vec3::Z * 0.015;

    let petal_count = 7usize;
    let petal_length = 0.11_f32;
    let petal_width = 0.07_f32;

    for i in 0..petal_count {
        let angle =
            i as f32 * std::f32::consts::TAU / petal_count as f32;

        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let tangent = Vec3::new(-angle.sin(), angle.cos(), 0.0);

        // Лепесток слегка приподнят вверх.
        let outer =
            center + radial * petal_length + Vec3::Z * 0.035;

        let inner =
            center - radial * 0.018;

        let left =
            center + radial * 0.045 + tangent * petal_width * 0.5;

        let right =
            center + radial * 0.045 - tangent * petal_width * 0.5;

        foliage.faces.push(
            Polygon::quad(
                outer,
                left,
                inner,
                right,
            ),
        );

        foliage.cloud.push(center);
        foliage.cloud.push(outer);

        foliage.count += 1;
    }

        // Сердцевина цветка закрывает зелёную макушку кактуса.
    let center_radius = 0.070_f32;
    let center_z = center + Vec3::Z * 0.015;

    for i in 0..petal_count {
        let angle0 =
            i as f32 * std::f32::consts::TAU / petal_count as f32;
        let angle1 =
            (i + 1) as f32 * std::f32::consts::TAU / petal_count as f32;

        let p1 = center_z
            + Vec3::new(angle0.cos(), angle0.sin(), 0.0) * center_radius;

        let p2 = center_z
            + Vec3::new(angle1.cos(), angle1.sin(), 0.0) * center_radius;

        foliage.faces.push(
            Polygon::triangle(center_z, p1, p2).oriented(Vec3::Z),
        );
    }

    foliage
}

/// Толстые мясистые листья агавы.
/// Формируют низкую плотную прикорневую розетку без ствола.
fn build_agave_leaves(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("agave_leaves").rng();

    let center = skeleton
        .points
        .iter()
        .max_by(|a, b| {
            a.position
                .z
                .partial_cmp(&b.position.z)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|point| point.position)
        .unwrap_or(Vec3::ZERO);

    // От наружных широких листьев к молодым вертикальным в центре.
    let rings = [
        // Нижние взрослые листья — расходятся наружу.
        (9usize, 0.76_f32, 0.30_f32),

        // Второй ярус уже заметно поднимается.
        (8usize, 0.72_f32, 0.65_f32),

        // Внутренние листья растут преимущественно вверх.
        (7usize, 0.68_f32, 1.15_f32),

        // Молодые центральные листья почти вертикальные.
        (5usize, 0.60_f32, 1.70_f32),
    ];

    for (ring_index, (leaf_count, length, _lift)) in
        rings.into_iter().enumerate()
    {
        let angle_offset =
            rng.random_range(0.0_f32..std::f32::consts::TAU);

        for i in 0..leaf_count {
            let angle =
                angle_offset
                    + i as f32 * std::f32::consts::TAU
                        / leaf_count as f32
                    + rng.random_range(-0.07_f32..=0.07_f32);

            let radial =
                Vec3::new(angle.cos(), angle.sin(), 0.0);

            let tangent =
                Vec3::new(-angle.sin(), angle.cos(), 0.0);

            let leaf_length =
                length * rng.random_range(0.90_f32..=1.10_f32);

            // У агавы листья значительно шире, чем у юкки.
            let half_width = match ring_index {
                0 => rng.random_range(0.14_f32..=0.17_f32),
                1 => rng.random_range(0.12_f32..=0.15_f32),
                2 => rng.random_range(0.09_f32..=0.12_f32),
                _ => rng.random_range(0.06_f32..=0.09_f32),
            };

            let (horizontal, vertical) = match ring_index {
                // Наружные листья расходятся в стороны, но тоже немного подняты.
                0 => (0.90_f32, 0.45_f32),

                // Второй ряд уже растёт заметно вверх.
                1 => (0.65_f32, 0.80_f32),

                // Внутренние листья почти вертикальные.
                2 => (0.35_f32, 1.15_f32),

                // Центральные листья направлены практически строго вверх.
                _ => (0.15_f32, 1.40_f32),
            };

            let dir =
                (
                    radial * horizontal
                        + Vec3::Z * vertical
                )
                .normalize_or_zero();

            // Все листья выходят практически из одной прикорневой розетки.
            let base =
                center
                    + radial * rng.random_range(0.015_f32..=0.045_f32)
                    + Vec3::Z * ring_index as f32 * 0.012;

            // Средняя точка лежит практически на прямой от основания к кончику.
            // Небольшой подъём нужен только для выраженного центрального ребра.
            let middle =
                base + dir * leaf_length * 0.58;

            let tip =
                base
                    + dir * leaf_length
                    + Vec3::Z * if ring_index == 0 {
                        -0.05
                    } else {
                        0.01
                    };

            // Основание широкое, середина мясистая,
            // затем лист резко сужается к острию.
            let left_base =
                base - tangent * half_width * 0.85;
            let right_base =
                base + tangent * half_width * 0.85;

            // Лист остаётся широким почти до середины,
            // что создаёт характерную мясистую форму агавы.
            let left_mid =
                middle - tangent * half_width * 0.88;
            let right_mid =
                middle + tangent * half_width * 0.88;

            // Центральный гребень делает лист агавы мясистым,
            // а не плоской треугольной пластиной.
            let ridge_base =
                base + Vec3::Z * 0.045;

            let ridge_mid =
                middle + Vec3::Z * 0.085;

            // Левая половина листа.
            foliage.faces.push(Polygon::quad(
                left_base,
                ridge_base,
                ridge_mid,
                left_mid,
            ));

            // Правая половина листа.
            foliage.faces.push(Polygon::quad(
                ridge_base,
                right_base,
                right_mid,
                ridge_mid,
            ));

            // Заострённая левая часть.
            foliage.faces.push(Polygon::triangle(
                left_mid,
                ridge_mid,
                tip,
            ));

            // Заострённая правая часть.
            foliage.faces.push(Polygon::triangle(
                ridge_mid,
                right_mid,
                tip,
            ));

            // Облако точек повторяет поверхность каждого мясистого листа агавы.
            // Точки идут от широкого основания через середину к острому кончику.
            let cloud_points_per_leaf = 15usize;

            for point_index in 0..cloud_points_per_leaf {
                let t =
                    (point_index as f32 + 0.5) / cloud_points_per_leaf as f32;

                // Центральная линия точно следует геометрии листа:
                // основание -> середина -> кончик.
                let center_line = if t <= 0.58 {
                    let local_t = t / 0.58;
                    base.lerp(middle, local_t)
                } else {
                    let local_t = (t - 0.58) / 0.42;
                    middle.lerp(tip, local_t)
                };

                // Агава широкая у основания и в средней части,
                // после чего лист быстро сужается к острию.
                let width_factor = if t <= 0.58 {
                    0.85 + (t / 0.58) * 0.15
                } else {
                    1.0 - ((t - 0.58) / 0.42)
                };

                let local_half_width = half_width * width_factor;

                let sideways =
                    rng.random_range(-local_half_width..=local_half_width);

                // Небольшой подъём к центральному гребню сохраняет
                // характерную мясистую форму листа.
                let ridge_height =
                    0.045 + 0.040 * (1.0 - (2.0 * t - 1.0).abs());

                foliage.cloud.push(
                    center_line
                        + tangent * sideways
                        + Vec3::Z * ridge_height,
                );
            }

            foliage.count += 1;
        }
    }

    foliage
}

/// Тёмная кромка по боковым краям листьев агавы.
/// Повторяет геометрию основной розетки, чтобы листья
/// визуально отделялись друг от друга.
pub(super) fn build_agave_edges(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut edges = Foliage::default();
    let mut rng = config.seed.with_label("agave_leaves").rng();

    let center = skeleton
        .points
        .iter()
        .max_by(|a, b| {
            a.position
                .z
                .partial_cmp(&b.position.z)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|point| point.position)
        .unwrap_or(Vec3::ZERO);

    let rings = [
        (9usize, 0.76_f32),
        (8usize, 0.72_f32),
        (7usize, 0.68_f32),
        (5usize, 0.60_f32),
    ];

    for (ring_index, (leaf_count, length)) in
        rings.into_iter().enumerate()
    {
        let angle_offset =
            rng.random_range(0.0_f32..std::f32::consts::TAU);

        for i in 0..leaf_count {
            let angle =
                angle_offset
                    + i as f32 * std::f32::consts::TAU
                        / leaf_count as f32
                    + rng.random_range(-0.07_f32..=0.07_f32);

            let radial =
                Vec3::new(angle.cos(), angle.sin(), 0.0);

            let tangent =
                Vec3::new(-angle.sin(), angle.cos(), 0.0);

            let leaf_length =
                length * rng.random_range(0.90_f32..=1.10_f32);

            let half_width = match ring_index {
                0 => rng.random_range(0.14_f32..=0.17_f32),
                1 => rng.random_range(0.12_f32..=0.15_f32),
                2 => rng.random_range(0.09_f32..=0.12_f32),
                _ => rng.random_range(0.06_f32..=0.09_f32),
            };

            let (horizontal, vertical) = match ring_index {
                0 => (0.90_f32, 0.45_f32),
                1 => (0.65_f32, 0.80_f32),
                2 => (0.35_f32, 1.15_f32),
                _ => (0.15_f32, 1.40_f32),
            };

            let dir =
                (radial * horizontal + Vec3::Z * vertical)
                    .normalize_or_zero();

            let base =
                center
                    + radial * rng.random_range(0.015_f32..=0.045_f32)
                    + Vec3::Z * ring_index as f32 * 0.012;

            let middle =
                base + dir * leaf_length * 0.58;

            let tip =
                base
                    + dir * leaf_length
                    + Vec3::Z * if ring_index == 0 {
                        -0.05
                    } else {
                        0.01
                    };

            let left_base =
                base - tangent * half_width * 0.85;
            let right_base =
                base + tangent * half_width * 0.85;

            let left_mid =
                middle - tangent * half_width * 0.88;
            let right_mid =
                middle + tangent * half_width * 0.88;

            // Толщина тёмной кромки.
            let edge_width = 0.006_f32;

            // Немного смещаем кромку вверх,
            // чтобы она не мерцала вместе с поверхностью листа.
            let z_offset = Vec3::Z * 0.003;

            // Левая кромка: основание -> середина.
            edges.faces.push(Polygon::quad(
                left_base + z_offset,
                left_base + tangent * edge_width + z_offset,
                left_mid + tangent * edge_width + z_offset,
                left_mid + z_offset,
            ));

            // Левая кромка: середина -> кончик.
            edges.faces.push(Polygon::triangle(
                left_mid + z_offset,
                left_mid + tangent * edge_width + z_offset,
                tip + z_offset,
            ));

            // Правая кромка: основание -> середина.
            edges.faces.push(Polygon::quad(
                right_base - tangent * edge_width + z_offset,
                right_base + z_offset,
                right_mid + z_offset,
                right_mid - tangent * edge_width + z_offset,
            ));

            // Правая кромка: середина -> кончик.
            edges.faces.push(Polygon::triangle(
                right_mid - tangent * edge_width + z_offset,
                right_mid + z_offset,
                tip + z_offset,
            ));
        }
    }

    edges
}

/// Длинные мечевидные листья юкки.
/// Листья образуют плотную радиальную розетку на верхушке короткого ствола.
fn build_yucca_leaves(
    skeleton: &PlantSkeleton,
    config: &PlantConfig,
) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("yucca_leaves").rng();

    let Some(crown) = skeleton
        .points
        .iter()
        .max_by(|a, b| {
            a.position
                .z
                .partial_cmp(&b.position.z)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|point| point.position)
    else {
        return foliage;
    };

        let rings = [
            // Наружный ярус — длинные листья расходятся широко в стороны.
            (16usize, 0.82_f32, 0.20_f32),

            // Средний ярус формирует основной объём розетки.
            (13usize, 0.76_f32, 0.42_f32),

            // Внутренние листья направлены заметно вверх.
            (10usize, 0.68_f32, 0.70_f32),

            // Самые молодые центральные листья — почти вертикальные.
            (8usize, 0.56_f32, 0.95_f32),
        ];

    for (ring_index, (leaf_count, length, upward)) in
        rings.into_iter().enumerate()
    {
        let angle_offset =
            rng.random_range(0.0_f32..std::f32::consts::TAU);

        for i in 0..leaf_count {
            let angle =
                angle_offset
                    + i as f32 * std::f32::consts::TAU
                        / leaf_count as f32
                    + rng.random_range(-0.08_f32..=0.08_f32);

            let radial =
                Vec3::new(angle.cos(), angle.sin(), 0.0);

            let tangent =
                Vec3::new(-angle.sin(), angle.cos(), 0.0);

            let leaf_length =
                length * rng.random_range(0.88_f32..=1.12_f32);

            let half_width = match ring_index {
                0 => rng.random_range(0.032_f32..=0.042_f32),
                1 => rng.random_range(0.034_f32..=0.044_f32),
                2 => rng.random_range(0.036_f32..=0.046_f32),
                _ => rng.random_range(0.030_f32..=0.040_f32),
            };

            // Наружные листья почти горизонтальные и слегка опускаются,
            // внутренние заметно сильнее направлены вверх.
            let lift = upward
                + rng.random_range(-0.06_f32..=0.06_f32);

            let dir =
                (radial * (1.0 - lift * 0.35) + Vec3::Z * lift)
                    .normalize_or_zero();

            let base =
                crown
                    + radial * rng.random_range(0.030_f32..=0.060_f32)
                    + Vec3::Z * ring_index as f32 * 0.018;

            // Небольшой изгиб делает лист менее плоским:
            // основание -> середина -> острый кончик.
            let middle =
                base
                    + dir * leaf_length * 0.55
                    + Vec3::Z * if ring_index == 0 { 0.10 } else { 0.08 };

            let tip =
                base
                    + dir * leaf_length
                    + Vec3::Z * if ring_index == 0 { -0.04 } else { 0.02 };

            let left_base = base - tangent * half_width * 0.55;
            let right_base = base + tangent * half_width * 0.55;

            let left_mid = middle - tangent * half_width;
            let right_mid = middle + tangent * half_width;

            // Первая половина листа.
            foliage.faces.push(Polygon::quad(
                left_base,
                right_base,
                right_mid,
                left_mid,
            ));

            // Вторая половина с острым кончиком.
            foliage.faces.push(Polygon::triangle(
                left_mid,
                right_mid,
                tip,
            ));

            // Облако точек повторяет реальную поверхность листа юкки.
            // Точки распределяются от основания через середину к кончику.
            let cloud_points_per_leaf = 9usize;

            for point_index in 0..cloud_points_per_leaf {
                let t = (point_index as f32 + 0.5) / cloud_points_per_leaf as f32;

                // Центральная линия следует тому же изгибу,
                // что и визуальная геометрия листа.
                let center_line = if t <= 0.55 {
                    let local_t = t / 0.55;
                    base.lerp(middle, local_t)
                } else {
                    let local_t = (t - 0.55) / 0.45;
                    middle.lerp(tip, local_t)
                };

                // Ширина возрастает к середине листа
                // и постепенно сужается к острому кончику.
                let width_factor = if t <= 0.55 {
                    0.55 + (t / 0.55) * 0.45
                } else {
                    1.0 - ((t - 0.55) / 0.45)
                };

                let local_half_width = half_width * width_factor;

                // Несколько точек поперёк листовой пластины,
                // чтобы облако показывало не линию, а сам лист.
                let sideways =
                    rng.random_range(-local_half_width..=local_half_width);

                foliage.cloud.push(
                    center_line + tangent * sideways,
                );
            }

            foliage.count += 1;
        }
    }

    foliage
}

/// Листья-ромбики на терминальных ветках уровня >= `min_level`.
pub(super) fn build_cactus_needles(skeleton: &PlantSkeleton, _config: &PlantConfig) -> Foliage {
    let mut foliage = Foliage::default();

    // Короткие иголки рядами вдоль каждого побега.
    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];

        let branch = to.position - from.position;
        let length = branch.length();

        if length <= 0.001 {
            continue;
        }

        let dir = branch.normalize();

        // Базис вокруг побега.
        let side0 = dir.cross(Vec3::Z).normalize_or_zero();
        let side0 = if side0 == Vec3::ZERO {
            Vec3::X
        } else {
            side0
        };

        let pitch = dir.cross(side0).normalize_or_zero();

        // Несколько вертикальных рядов иголок вокруг кактуса.
        let rib_count = 8usize;

        // Иголки идут снизу вверх с небольшим интервалом.
        let rows = ((length / 0.14).ceil() as usize).max(3);

        for row in 1..rows {
            let t = row as f32 / rows as f32;

            // Не ставим иголки совсем у основания и на самой макушке.
            if t < 0.10 || t > 0.88 {
                continue;
            }

            let center = from.position + branch * t;

            for rib in 0..rib_count {
                let angle =
                    rib as f32 * std::f32::consts::TAU / rib_count as f32;

                let radial =
                    side0 * angle.cos() + pitch * angle.sin();

                // Примерный радиус побега.
                let radius =
                    from.radius + (to.radius - from.radius) * t;

                let base = center + radial * radius * 1.08;

                // Небольшая светлая колючка наружу и чуть вверх.
                let needle_length =
                    0.045_f32 + (row as f32 * 0.013 + rib as f32 * 0.009) % 0.055;

                let tip =
                    base + radial * needle_length + Vec3::Z * 0.012;

                // Узкий треугольник вместо толстой ветки.
                let tangent =
                    (-side0 * angle.sin() + pitch * angle.cos())
                        .normalize_or_zero();

                let half_width = 0.005_f32;

                let needle_base_left =
                    base - tangent * half_width;

                let needle_base_right =
                    base + tangent * half_width;

                let needle_tip_left =
                    tip - tangent * 0.002;

                let needle_tip_right =
                    tip + tangent * 0.002;

                foliage.faces.push(
                    Polygon::quad(
                        needle_base_left,
                        needle_base_right,
                        needle_tip_right,
                        needle_tip_left,
                    ),
                );

                foliage.cloud.push(base);
                foliage.cloud.push(tip);

                foliage.count += 1;
            }
        }
    }
    
    foliage
}

/// Узкие листья вдоль свисающих прядей ивы, а не только на концах.
/// Отдельный поток случайности сохраняет детерминированность генерации.
fn build_willow_leaves(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    let mut foliage = Foliage::default();
    let mut rng = config.seed.with_label("willow_foliage_along_strands_v1").rng();
    let cfg = &config.foliage;

    for segment in &skeleton.segments {
        let from = skeleton.points[segment.from];
        let to = skeleton.points[segment.to];
        // В build_willow свисающие пряди имеют branch_id >= 1000.
        // Ствол и толстые несущие ветви оставляем без листьев.
        if to.branch_id < 1000 || to.level < 10 {
            continue;
        }
        let axis = to.position - from.position;
        let length = axis.length();
        if length < 0.025 {
            continue;
        }
        let dir = axis / length;
        let side = {
            let candidate = dir.cross(Vec3::Z).normalize_or_zero();
            if candidate.length_squared() < 0.001 { Vec3::X } else { candidate }
        };
        // Не более 4 точек крепления на сегмент: сдерживаем FPS.
        let anchors = ((length / 0.24).ceil() as usize).clamp(1, 4);
        for i in 0..anchors {
            let t = (i as f32 + 0.5) / anchors as f32;
            let center = from.position.lerp(to.position, t);
            if center.z < 0.18 { continue; }
            // Парные листья расходятся от оси пряди в разные стороны.
            for side_sign in [-1.0_f32, 1.0_f32] {
                if rng.random_range(0.0_f32..1.0_f32) > 0.88 { continue; }
                let spread = side * side_sign;
                let outward = (spread * 0.92 + dir * 0.20
                    + Vec3::Z * rng.random_range(-0.18_f32..=0.05_f32))
                    .normalize_or_zero();
                let leaf_len = cfg.length * rng.random_range(0.75_f32..=1.15_f32);
                let leaf_width = cfg.width * rng.random_range(0.75_f32..=1.10_f32);
                let tangent = (dir.cross(outward)).normalize_or_zero();
                let tangent = if tangent.length_squared() < 0.001 { Vec3::Y } else { tangent };
                let base = center + spread * 0.018;
                let corners = on_ground([
                    base + outward * leaf_len,
                    base + tangent * leaf_width * 0.5,
                    base - outward * leaf_len * 0.20,
                    base - tangent * leaf_width * 0.5,
                ]);
                foliage.faces.push(Polygon::quad(
                    corners[0], corners[1], corners[2], corners[3],
                ));
                foliage.cloud.extend(corners[..cfg.cloud_points.clamp(1, 4)].iter().copied());
                foliage.count += 1;
            }
        }
    }
    foliage
}

fn build_leafy(skeleton: &PlantSkeleton, config: &PlantConfig) -> Foliage {
    let mut rng = config.seed.with_label("foliage").rng();
    let cfg = &config.foliage;

    // Единственный способ размещения кроны — на терминальных ветках.
    let FoliagePlacement::Terminal { min_level } = cfg.placement;

    let mut foliage = Foliage::default();    

    for segment in &skeleton.segments {
        if skeleton.points[segment.to].level < min_level {
            continue;
        }
        if !is_terminal(skeleton, segment) {
            continue;
        }
        for _ in 0..cfg.per_anchor.max(1) {
            let leaf = leaf_quad(skeleton, segment, cfg, &mut rng);
            let cloud = leaf_cloud_points(&leaf, cfg.cloud_points);
            foliage.faces.push(leaf.polygon);
            foliage.cloud.extend(cloud);
            foliage.count += 1;
        }
    }
    foliage
}

/// Один лист: полигон + опорные точки для облака.
struct LeafQuad {
    /// До четырёх опорных точек (кончик, основание и т.п.).
    corners: [Vec3; 4],
    /// Плоский полигон.
    polygon: Polygon,
}

/// Один лист-ромбик на конце терминальной ветки.
fn leaf_quad(
    skeleton: &PlantSkeleton,
    segment: &SkeletonSegment,
    cfg: &FoliageConfig,
    rng: &mut StdRng,
) -> LeafQuad {
    let tip = skeleton.points[segment.to].position;
    let base = skeleton.points[segment.from].position;
    let dir = (tip - base).normalize_or_zero();
    let dir = if dir == Vec3::ZERO { Vec3::Z } else { dir };

    // Базис, перпендикулярный ветке: `side` и `pitch`.
    let up = Vec3::Z;
    let side0 = dir.cross(up).normalize_or_zero();
    let (side0, pitch0) = if side0 == Vec3::ZERO {
        (Vec3::X, Vec3::Y)
    } else {
        (side0, dir.cross(side0).normalize_or_zero())
    };

    // Поворот листа вокруг оси ветки: крона получается объёмной.
    let rot = rng.random_range(0.0..std::f32::consts::TAU);
    let side = side0 * rot.cos() + pitch0 * rot.sin();
    let pitch = pitch0 * rot.cos() - side0 * rot.sin();

    // Лист смотрит наружу-вверх от ветки.
    let out = (dir + pitch * 0.55 + side * 0.15).normalize_or_zero();

    let len = cfg.length;
    let wid = cfg.width;

    let c0 = tip + out * len; // кончик
    let c1 = tip + side * wid * 0.5; // правая
    let c2 = tip - out * len * 0.3; // основание (чуть назад)
    let c3 = tip - side * wid * 0.5; // левая

    // Лист не должен уходить под землю (z = 0): зажимаем углы на уровень
    // земли — так облако и визуальный меш остаются на/над плоскостью.
    let [c0, c1, c2, c3] = on_ground([c0, c1, c2, c3]);

    let polygon = Polygon::quad(c0, c1, c2, c3);
    LeafQuad {
        corners: [c0, c1, c2, c3],
        polygon,
    }
}

/// Зажать Z всех точек на уровень земли (z >= 0).
fn on_ground(mut pts: [Vec3; 4]) -> [Vec3; 4] {
    for p in &mut pts {
        p.z = p.z.max(0.0);
    }
    pts
}

/// Точки облака для одного листа: опорные вершины (не более `count`).
fn leaf_cloud_points(leaf: &LeafQuad, count: usize) -> Vec<Vec3> {
    let count = count.clamp(1, 4);
    leaf.corners[..count].to_vec()
}
