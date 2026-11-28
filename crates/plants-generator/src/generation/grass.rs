//! Трава: пучки травинок (объёмная визуальная модель + облако точек).
//!
//! Пучок — набор тонких вытянутых четырёхугольников-травинок, расходящихся
//! из одного основания и клонящихся от центра. Облако точек даёт не каждая
//! травинка, а весь пучок целиком — несколько точек, описывающих его объём.
//! Так на поле из тысяч пучков облако остаётся «читабельным» для лидара,
//! а не превращается в сплошную массу.

use bevy::{
    color::Color,
    math::{Vec2, Vec3},
};
use rand::RngExt;

use generation_core::geometry::Polygon;
use generation_core::{PointCloud, Seed};

use super::config::{PlantConfig, PlantPreset};
use super::part::Part;

/// Один пучок травы (одиночный объект или элемент поля).
#[derive(Debug, Clone)]
pub struct GrassTuft {
    /// Часть-пучок: полигоны травинок + облако точек.
    pub part: Part,
    /// Полное облако точек пучка.
    pub point_cloud: PointCloud,
    /// Высота пучка, м.
    pub height: f32,
    /// Радиус пучка, м.
    pub radius: f32,
    /// Число травинок.
    pub blade_count: usize,
}

/// Пучок, расставленный на поле вокруг центра.
#[derive(Debug, Clone)]
pub struct PlacedTuft {
    /// Положение центра пучка на карте (ось Z — вверх).
    pub position: Vec2,
    /// Поворот пучка вокруг вертикали, радианы.
    pub rotation: f32,
    /// Сам пучок.
    pub tuft: GrassTuft,
}

/// Сгенерировать пучок травы по конфигурации (детерминированно от `seed`).
pub fn generate_tuft(config: &PlantConfig, seed: Seed) -> GrassTuft {
    if config.preset == PlantPreset::Wheat {
        return generate_wheat_tuft(config, seed);
    }
    if config.preset == PlantPreset::Sunflower {
        return generate_sunflower_tuft(config, seed);
    }
    if config.preset == PlantPreset::Corn {
        return generate_corn_tuft(config, seed);
    }
    let mut rng = seed.with_label("tuft").rng();
    let g = &config.grass;

    let blade_count = rng.random_range(g.blades_min..=g.blades_max);
    let tuft_height = rng.random_range(g.tuft_height_min..=g.tuft_height_max);

    let mut faces: Vec<Polygon> = Vec::with_capacity(blade_count);
    let half_w = g.blade_width * 0.5;

    // Плотная сердцевина + редкая окраина: распределение по радиусу ближе к центру.
    for i in 0..blade_count {
        let angle = std::f32::consts::TAU * i as f32 / blade_count as f32
            + rng.random_range(-0.4..0.4);
        let dist =
            rng.random_range(0.0f32..1.0).powf(1.6) * g.tuft_radius.max(0.01);
        let base = Vec3::new(angle.cos() * dist, angle.sin() * dist, 0.0);

        // Индивидуальная высота и наклон травинки.
        let h = tuft_height * rng.random_range(0.55..1.05);
        let lean_ang = rng.random_range(-0.6..0.6) + angle;
        let lean = rng.random_range(0.0..1.0) * g.blade_bend;
        let tip = base + Vec3::new(lean_ang.cos(), lean_ang.sin(), 0.0) * (lean * h * 0.55);
        let tip = tip + Vec3::Z * h;

        // Травинка — плоский четырёхугольник (ширина у основания, к кончику уже).
        let perp = Vec3::new(-angle.sin(), angle.cos(), 0.0);
        let tip_w = half_w * rng.random_range(0.15..0.45);
        let b0 = base + perp * half_w;
        let b1 = base - perp * half_w;
        let t0 = tip + perp * tip_w;
        let t1 = tip - perp * tip_w;
        faces.push(Polygon::quad(b0, b1, t1, t0).oriented(Vec3::Z));
    }

    // Облако точек: весь пучок, а не каждая травинка. Несколько точек в объёме
    // пучка — плотнее к основанию и к центру, чтобы лидар видел «кустик».
    let pts = g.tuft_cloud_points.clamp(4, 64);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);

    for _ in 0..pts {
        let a = rng.random_range(0.0..std::f32::consts::TAU);
        let dist = rng.random_range(0.0f32..1.0).powf(1.5) * g.tuft_radius.max(0.01);
        let h = tuft_height * rng.random_range(0.15..1.0);

        cloud.push(Vec3::new(
            a.cos() * dist,
            a.sin() * dist,
            h,
        ));
    }

    let part = Part::new("пучок травы", g.color, faces, true, cloud);
    let point_cloud = part.collect_cloud();

    GrassTuft {
        part,
        point_cloud,
        height: tuft_height,
        radius: g.tuft_radius,
        blade_count,
    }
}

/// Сгенерировать пучок пшеницы: тонкие стебли с колосьями.
fn generate_wheat_tuft(config: &PlantConfig, seed: Seed) -> GrassTuft {
    let mut rng = seed.with_label("wheat_tuft").rng();
    let g = &config.grass;

    let blade_count = rng.random_range(g.blades_min..=g.blades_max);
    let tuft_height = rng.random_range(g.tuft_height_min..=g.tuft_height_max);

    let mut faces: Vec<Polygon> = Vec::with_capacity(blade_count * 10);

    // Сохраняем положение каждого стебля, чтобы облако точек
    // повторяло реальную геометрию пшеницы.
    let mut wheat_stalks: Vec<(Vec3, Vec3, f32)> =
        Vec::with_capacity(blade_count);

    let mut wheat_leaves: Vec<(Vec3, Vec3)> =
        Vec::with_capacity(blade_count * 2); 

    for i in 0..blade_count {
        let angle = std::f32::consts::TAU * i as f32 / blade_count as f32
            + rng.random_range(-0.35..0.35);

        let dist =
            rng.random_range(0.0f32..1.0).sqrt() * g.tuft_radius.max(0.01);

        let base = Vec3::new(
            angle.cos() * dist,
            angle.sin() * dist,
            0.0,
        );

        let h = tuft_height * rng.random_range(0.82..1.05);

        let lean_angle = angle + rng.random_range(-0.35..0.35);
        let lean = rng.random_range(0.0..1.0) * g.blade_bend;

        let top = base
            + Vec3::new(lean_angle.cos(), lean_angle.sin(), 0.0)
                * (lean * h * 0.25)
            + Vec3::Z * h;

        wheat_stalks.push((base, top, h));    

        // Тонкий вертикальный стебель.
        let stem_half_width = g.blade_width * 0.5;
        let perp = Vec3::new(-lean_angle.sin(), lean_angle.cos(), 0.0);

        let s0 = base + perp * stem_half_width;
        let s1 = base - perp * stem_half_width;
        let s2 = top - perp * stem_half_width * 0.65;
        let s3 = top + perp * stem_half_width * 0.65;

        faces.push(
            Polygon::quad(s0, s1, s2, s3)
                .oriented(Vec3::Z),
        );

        // Два узких листа на стебле.
        for leaf_index in 0..2 {
            let leaf_height = if leaf_index == 0 { 0.38 } else { 0.58 };
            let leaf_side = if leaf_index == 0 { 1.0 } else { -1.0 };

            let leaf_base = base
                + (top - base) * leaf_height;

            let leaf_length = h * rng.random_range(0.10..0.16);
            let leaf_width = g.blade_width * 1.5;

            let leaf_tip = leaf_base
                + perp * (leaf_side * leaf_length * 0.45)
                + Vec3::Z * (leaf_length * 0.55);

            wheat_leaves.push((leaf_base, leaf_tip));    

            let l0 = leaf_base - perp * leaf_width;
            let l1 = leaf_base + perp * leaf_width;
            let l2 = leaf_tip;

            faces.push(
                Polygon::triangle(l0, l1, l2)
                    .oriented(Vec3::Z),
            );
        }

        // Колос: отдельные колоски располагаются попеременно
        // по сторонам стебля и сужаются к верхушке.
        let ear_height = h * rng.random_range(0.14..0.18);
        let spikelets = 8usize;

        for segment in 0..spikelets {
            let t = segment as f32 / (spikelets - 1) as f32;

            let center = top + Vec3::Z * (ear_height * t);

            // Нижняя и верхняя части колоса немного уже середины.
            let shape = (std::f32::consts::PI * t).sin();
            let spikelet_length =
                g.blade_width * (1.3 + shape * 1.0);

            let spikelet_height = ear_height * 0.16;

            // Чередуем колоски слева и справа.
            let side = if segment % 2 == 0 { 1.0 } else { -1.0 };

            let inner = center - perp * (spikelet_length * 0.15 * side);
            let outer = center + perp * (spikelet_length * side);

            let p0 = inner - Vec3::Z * (spikelet_height * 0.35);
            let p1 = outer;
            let p2 = inner + Vec3::Z * spikelet_height;

            faces.push(
                Polygon::triangle(p0, p1, p2)
                    .oriented(Vec3::Z),
            );
            // Тонкая ость, выходящая из колоска вверх и наружу.
            let awn_start = outer;
            let awn_end = outer
                + perp * (side * g.blade_width * 0.8)
                + Vec3::Z * (ear_height * 0.32);

            let awn_half_width = g.blade_width * 0.10;

            let a0 = awn_start - perp * awn_half_width;
            let a1 = awn_start + perp * awn_half_width;
            let a2 = awn_end + perp * awn_half_width * 0.25;
            let a3 = awn_end - perp * awn_half_width * 0.25;

            faces.push(
                Polygon::quad(a0, a1, a2, a3)
                    .oriented(Vec3::Z),
            );
        }
    }

    // Облако точек повторяет реальные стебли и колосья пшеницы.
let points_per_stalk = 12usize;
let points_per_ear = 8usize;

let pts = wheat_stalks.len() * (points_per_stalk + points_per_ear);
let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);

for &(base, top, h) in &wheat_stalks {
    // Точки непосредственно вдоль стебля.
    for point_index in 0..points_per_stalk {
        let t = point_index as f32 / (points_per_stalk - 1) as f32;

        let center = base + (top - base) * t;

        let jitter = Vec3::new(
            rng.random_range(-g.blade_width..g.blade_width),
            rng.random_range(-g.blade_width..g.blade_width),
            rng.random_range(-0.003..0.003),
        );

        cloud.push(center + jitter);
    }

        // Точки колоса над верхушкой стебля.
        let ear_height = h * 0.16;

        for point_index in 0..points_per_ear {
            let t = point_index as f32 / (points_per_ear - 1) as f32;

            let center = top + Vec3::Z * (ear_height * t);

            let width =
                g.blade_width * 2.2 * (std::f32::consts::PI * t).sin().max(0.25);

            let angle = rng.random_range(0.0..std::f32::consts::TAU);
            let radius = rng.random_range(0.0..width);

            cloud.push(
                center
                    + Vec3::new(
                        angle.cos() * radius,
                        angle.sin() * radius,
                        0.0,
                    ),
            );
        }
    }

    // Точки вдоль настоящих листьев пшеницы.
    for &(leaf_base, leaf_tip) in &wheat_leaves {
        let points_per_leaf = 5usize;

        for point_index in 0..points_per_leaf {
            let t = point_index as f32 / (points_per_leaf - 1) as f32;

            let center = leaf_base + (leaf_tip - leaf_base) * t;

            let jitter = Vec3::new(
                rng.random_range(-g.blade_width * 0.4..g.blade_width * 0.4),
                rng.random_range(-g.blade_width * 0.4..g.blade_width * 0.4),
                rng.random_range(-0.002..0.002),
            );

            cloud.push(center + jitter);
        }
    }

    let part = Part::new(
        "пшеница",
        g.color,
        faces,
        true,
        cloud,
    );

    let point_cloud = part.collect_cloud();

    GrassTuft {
        part,
        point_cloud,
        height: tuft_height * 1.15,
        radius: g.tuft_radius,
        blade_count,
    }
}

/// Сгенерировать подсолнечник: высокий стебель, крупные листья
/// и цветочная корзинка на верхушке.
fn generate_sunflower_tuft(config: &PlantConfig, seed: Seed) -> GrassTuft {
    let mut rng = seed.with_label("sunflower_tuft").rng();
    let g = &config.grass;

    let height = rng.random_range(g.tuft_height_min..=g.tuft_height_max);
    // Геометрия подсолнечника разделена по цветам.
    let mut green_faces: Vec<Polygon> = Vec::new();
    let mut yellow_faces: Vec<Polygon> = Vec::new();
    let mut brown_faces: Vec<Polygon> = Vec::new();
    let mut receptacle_faces: Vec<Polygon> = Vec::new();

    // Подсолнечник слегка отклоняется от вертикали.
    let lean_angle = rng.random_range(0.0..std::f32::consts::TAU);
    let lean = g.blade_bend * height * 0.08;

    let base = Vec3::ZERO;
    let top = Vec3::new(
        lean_angle.cos() * lean,
        lean_angle.sin() * lean,
        height,
    );

    // Толстый зелёный стебель.
    // Делаем его крестом из двух плоскостей, чтобы он был заметен
    // при взгляде с разных направлений.
    let stem_half_width = g.blade_width * 0.5;

    let dir_a = Vec3::new(1.0, 0.0, 0.0);
    let dir_b = Vec3::new(0.0, 1.0, 0.0);

    for dir in [dir_a, dir_b] {
        let b0 = base - dir * stem_half_width;
        let b1 = base + dir * stem_half_width;
        let t0 = top + dir * stem_half_width * 0.75;
        let t1 = top - dir * stem_half_width * 0.75;

        green_faces.push(
            Polygon::quad(b0, b1, t0, t1)
                .oriented(Vec3::Z),
        );
    }

    let mut sunflower_leaves: Vec<(Vec3, Vec3, Vec3, f32, f32)> = Vec::new();
    // Крупные листья располагаются попеременно вдоль стебля.
    let leaf_count = 9usize;

    for i in 0..leaf_count {
        let t = 0.18 + i as f32 * 0.075;
        let center = base + (top - base) * t;

        let angle =
            lean_angle + i as f32 * 2.35 + rng.random_range(-0.25..0.25);

        let side = Vec3::new(angle.cos(), angle.sin(), 0.0);

        let leaf_length = height * rng.random_range(0.15..0.22);
        let leaf_half_width = leaf_length * rng.random_range(0.20..0.27);

        // Лист немного поднимается от стебля, а кончик слегка опускается.
        let mid = center
            + side * (leaf_length * 0.48)
            + Vec3::Z * (leaf_length * 0.08);

        let tip = center
            + side * leaf_length
            - Vec3::Z * (leaf_length * rng.random_range(0.02..0.10));

        let across = Vec3::new(-side.y, side.x, 0.0);

        let p0 = center;
        let p1 = mid + across * leaf_half_width;
        let p2 = tip;
        let p3 = mid - across * leaf_half_width;

        sunflower_leaves.push((
            center,
            side,
            across,
            leaf_length,
            leaf_half_width,
        ));

        green_faces.push(
            Polygon::quad(p0, p1, p2, p3)
                .oriented(Vec3::Z),
        );
    }

    // Цветочная корзинка.
    // Она почти вертикальная, но немного наклонена в сторону наклона стебля.
    let flower_radius = height * rng.random_range(0.10..0.13);
    let petals = 18usize;

    let flower_center = top;

    let sun_direction = Vec3::new(1.0, 0.35, 0.25).normalize();

    let flower_forward = sun_direction;

    let world_up = Vec3::Z;

    let flower_right = world_up.cross(flower_forward).normalize();

    let flower_up = flower_forward.cross(flower_right).normalize();

    // Корзинка: передний диск, перекрытые основания лепестков и выпуклая задняя чашечка.
    // Все размеры привязаны к радиусу цветка, а не к фиксированным сантиметрам.
    let disk_radius = flower_radius * 0.57;
    let disk_center = flower_center + flower_forward * (flower_radius * 0.115);
    let petal_center = flower_center + flower_forward * (flower_radius * 0.035);

    // Диск расположен впереди лепестков, поэтому зелёная чашечка не образует
    // видимую полоску между коричневой сердцевиной и жёлтым венчиком.
    let disk_segments = 64usize;
    for i in 0..disk_segments {
        let a0 = std::f32::consts::TAU * i as f32 / disk_segments as f32;
        let a1 = std::f32::consts::TAU * (i + 1) as f32 / disk_segments as f32;
        let p0 = disk_center;
        let p1 = disk_center + flower_right * (a0.cos() * disk_radius)
            + flower_up * (a0.sin() * disk_radius);
        let p2 = disk_center + flower_right * (a1.cos() * disk_radius)
            + flower_up * (a1.sin() * disk_radius);
        brown_faces.push(Polygon::triangle(p0, p1, p2).oriented(flower_forward));
    }

    // Задняя часть не плоская: 3 концентрических кольца образуют чашу.
    // Её край немного меньше диска и скрыт основаниями лепестков.
    let rim_segments = 64usize;
    let cup_rings: [(f32, f32); 4] = [
        (0.0, -0.31),
        (0.40, -0.29),
        (0.76, -0.20),
        (0.94, -0.07),
    ];
    let cup_point = |radius_scale: f32, depth_scale: f32, angle: f32| {
        flower_center
            + flower_forward * (flower_radius * depth_scale)
            + (flower_right * angle.cos() + flower_up * angle.sin())
                * (disk_radius * radius_scale)
    };
    for ring in 0..(cup_rings.len() - 1) {
        let (inner_r, inner_z) = cup_rings[ring];
        let (outer_r, outer_z) = cup_rings[ring + 1];
        for i in 0..rim_segments {
            let a0 = std::f32::consts::TAU * i as f32 / rim_segments as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / rim_segments as f32;
            let p0 = cup_point(inner_r, inner_z, a0);
            let p1 = cup_point(outer_r, outer_z, a0);
            let p2 = cup_point(outer_r, outer_z, a1);
            let p3 = cup_point(inner_r, inner_z, a1);
            if ring == 0 {
                receptacle_faces.push(Polygon::triangle(p0, p1, p2).oriented(-flower_forward));
            } else {
                receptacle_faces.push(Polygon::quad(p0, p1, p2, p3).oriented(-flower_forward));
            }
        }
    }

    // Плавное крепление стебля к центральной точке задней чашечки.
    // Оно заходит в чашу, не создавая зелёной плоскости перед диском.
    let neck_start = top - Vec3::Z * (height * 0.085);
    let neck_end = cup_point(0.0, -0.31, 0.0) + flower_forward * (flower_radius * 0.045);
    let neck_axis = (neck_end - neck_start).normalize();
    let side_raw = neck_axis.cross(Vec3::Z);
    let neck_side = if side_raw.length_squared() < 0.001 {
        Vec3::X
    } else {
        side_raw.normalize()
    };
    let neck_up = neck_axis.cross(neck_side).normalize();
    let neck_sides = 12usize;
    let neck_radius = stem_half_width * 0.95;
    for i in 0..neck_sides {
        let a0 = std::f32::consts::TAU * i as f32 / neck_sides as f32;
        let a1 = std::f32::consts::TAU * (i + 1) as f32 / neck_sides as f32;
        let r0 = neck_side * a0.cos() + neck_up * a0.sin();
        let r1 = neck_side * a1.cos() + neck_up * a1.sin();
        green_faces.push(Polygon::quad(
            neck_start + r0 * neck_radius,
            neck_start + r1 * neck_radius,
            neck_end + r1 * neck_radius * 1.15,
            neck_end + r0 * neck_radius * 1.15,
        ));
    }

    // Семечки: небольшие вытянутые ромбики, уложенные по спирали
    // на передней поверхности диска. Два оттенка создают фактуру.
    let mut seed_dark_faces: Vec<Polygon> = Vec::new();
    let mut seed_light_faces: Vec<Polygon> = Vec::new();
    let seed_count = 210usize;
    let golden_angle = 2.3999632_f32;
    let seed_length = disk_radius * 0.105;
    let seed_width = disk_radius * 0.045;
    let seed_surface = disk_center + flower_forward * 0.0025;

    for i in 0..seed_count {
        let r = disk_radius * 0.92 * ((i as f32 + 0.5) / seed_count as f32).sqrt();
        let a = i as f32 * golden_angle;
        let center = seed_surface
            + flower_right * (a.cos() * r)
            + flower_up * (a.sin() * r);
        // Семечки направлены по касательной к концентрическим окружностям.
        let long_axis = flower_right * -a.sin() + flower_up * a.cos();
        let short_axis = flower_right * a.cos() + flower_up * a.sin();
        let length = seed_length * rng.random_range(0.78..1.10);
        let width = seed_width * rng.random_range(0.80..1.10);
        let p0 = center + long_axis * length * 0.5;
        let p1 = center + short_axis * width * 0.5;
        let p2 = center - long_axis * length * 0.5;
        let p3 = center - short_axis * width * 0.5;
        let target = if i % 5 == 0 {
            &mut seed_light_faces
        } else {
            &mut seed_dark_faces
        };
        target.push(Polygon::quad(p0, p1, p2, p3).oriented(flower_forward));
    }

    // Широкие лепестки с мягко закруглённым кончиком и лёгким изгибом назад.
    // Треугольники сохраняем также для точного облака точек.
    let mut petal_triangles: Vec<[Vec3; 3]> = Vec::new();
    for i in 0..petals {
        let angle = std::f32::consts::TAU * i as f32 / petals as f32;
        let radial = flower_right * angle.cos() + flower_up * angle.sin();
        let tangent = flower_right * -angle.sin() + flower_up * angle.cos();
        let root_radius = disk_radius * 0.76;
        let outer_length = flower_radius - root_radius;
        // Широкая середина и закруглённый (не игольчатый) конец.
        let sections: [(f32, f32); 6] = [
            (0.00, 0.50), (0.18, 0.82), (0.42, 1.00),
            (0.72, 0.91), (0.92, 0.52), (1.00, 0.08),
        ];
        let width = flower_radius * 0.105;
        let mut previous: Option<(Vec3, Vec3)> = None;
        for (t, width_scale) in sections {
            let center = petal_center
                + radial * (root_radius + outer_length * t)
                - flower_forward * (flower_radius * 0.11 * t * t);
            let left = center - tangent * (width * width_scale);
            let right = center + tangent * (width * width_scale);
            if let Some((old_left, old_right)) = previous {
                // Два треугольника на сегмент для плавной формы.
                for [p0, p1, p2] in [
                    [old_left, old_right, right],
                    [old_left, right, left],
                ] {
                    yellow_faces.push(Polygon::triangle(p0, p1, p2).oriented(flower_forward));
                    petal_triangles.push([p0, p1, p2]);
                }
            }
            previous = Some((left, right));
        }
    }

    // Облако точек подсолнуха: точки на стебле, листьях и цветочной корзинке.
    // Для одиночного подсолнуха нужна более плотная выборка, чем для пучка травы.
    // Настройка пресета остаётся верхним управляющим параметром в диапазоне 1536..4096.
    let pts = g.tuft_cloud_points.clamp(1536, 4096);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);

    // Стебель.
    let stem_points = pts / 4;
    for _ in 0..stem_points {
        let t = rng.random_range(0.0..1.0);
        let center = base + (top - base) * t;
        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let dist = rng.random_range(0.0..stem_half_width);
        cloud.push(center + Vec3::new(angle.cos() * dist, angle.sin() * dist, 0.0));
    }

    // Листья: сохраняем прежнее распределение, но выделяем больше точек.
    let leaf_points = pts * 3 / 10;
    for _ in 0..leaf_points {
        let leaf_index = rng.random_range(0..sunflower_leaves.len());
        let (center, side, across, leaf_length, leaf_max_half_width) =
            sunflower_leaves[leaf_index];
        let along = rng.random_range(0.05..1.0);
        let width_factor = (std::f32::consts::PI * along).sin();
        let leaf_half_width = leaf_max_half_width * width_factor;
        let sideways = rng.random_range(-leaf_half_width..leaf_half_width);
        cloud.push(
            center + side * (leaf_length * along) + across * sideways
                - Vec3::Z * (leaf_length * 0.05 * along),
        );
    }

    // Диск: равномерные точки по кругу в плоскости его видимой поверхности.
    let disk_points = pts / 4;
    for _ in 0..disk_points {
        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let radius = rng.random_range(0.0f32..1.0).sqrt() * disk_radius;
        cloud.push(
            disk_center + flower_right * (angle.cos() * radius)
                + flower_up * (angle.sin() * radius),
        );
    }

    // Точки выбираются непосредственно на новых изогнутых лепестках.
    while cloud.len() < pts {
        let [p0, p1, p2] = petal_triangles[rng.random_range(0..petal_triangles.len())];
        let u = rng.random_range(0.0f32..1.0).sqrt();
        let v = rng.random_range(0.0f32..1.0);
        cloud.push(p0 * (1.0 - u) + p1 * (u * (1.0 - v)) + p2 * (u * v));
    }

    let part = Part::new(
        "подсолнух",
        g.color,
        green_faces,
        true,
        cloud,
    )
    .child(Part::new(
        "зелёное цветоложе",
        Color::srgb(0.19, 0.32, 0.09),
        receptacle_faces,
        true,
        Vec::new(),
    ))
    .child(Part::new(
        "сердцевина",
        Color::srgb(0.22, 0.12, 0.05),
        brown_faces,
        true,
        Vec::new(),
    ))
    .child(Part::new(
        "тёмные семечки",
        Color::srgb(0.105, 0.065, 0.035),
        seed_dark_faces,
        true,
        Vec::new(),
    ))
    .child(Part::new(
        "светлые семечки",
        Color::srgb(0.35, 0.235, 0.115),
        seed_light_faces,
        true,
        Vec::new(),
    ))
    .child(Part::new(
        "лепестки",
        Color::srgb(0.95, 0.68, 0.08),
        yellow_faces,
        true,
        Vec::new(),
    ));

    let point_cloud = part.collect_cloud();

    GrassTuft {
        part,
        point_cloud,
        height: height + flower_radius,
        radius: flower_radius.max(g.tuft_radius),
        blade_count: 1,
    }
}

/// Сгенерировать кукурузу: цилиндрический стебель, изогнутые листья,
/// объёмные початки в зелёных обёртках и верхушечная метёлка.
fn generate_corn_tuft(config: &PlantConfig, seed: Seed) -> GrassTuft {
    use std::f32::consts::{PI, TAU};

    let mut rng = seed.with_label("corn_tuft").rng();
    let g = &config.grass;
    let height = rng.random_range(g.tuft_height_min..=g.tuft_height_max);
    let lean_angle = rng.random_range(0.0..TAU);
    let lean = g.blade_bend * height * 0.05;
    let base = Vec3::ZERO;
    let top = Vec3::new(lean_angle.cos() * lean, lean_angle.sin() * lean, height);

    let mut green_faces: Vec<Polygon> = Vec::new();
    let mut husk_faces: Vec<Polygon> = Vec::new();
    let mut cob_faces: Vec<Polygon> = Vec::new();
    let mut silk_faces: Vec<Polygon> = Vec::new();
    let mut tassel_faces: Vec<Polygon> = Vec::new();
    let mut leaf_triangles: Vec<[Vec3; 3]> = Vec::new();
    let mut cob_triangles: Vec<[Vec3; 3]> = Vec::new();
    let mut husk_triangles: Vec<[Vec3; 3]> = Vec::new();
    let mut tassel_segments: Vec<(Vec3, Vec3)> = Vec::new();

    // Цилиндрический стебель с небольшим сужением к верхушке.
    let stem_radius = (height * 0.011).max(g.blade_width * 0.28);
    let stem_sides = 12usize;
    for j in 0..stem_sides {
        let a0 = TAU * j as f32 / stem_sides as f32;
        let a1 = TAU * (j + 1) as f32 / stem_sides as f32;
        let r0 = Vec3::new(a0.cos(), a0.sin(), 0.0);
        let r1 = Vec3::new(a1.cos(), a1.sin(), 0.0);
        green_faces.push(Polygon::quad(
            base + r0 * stem_radius, base + r1 * stem_radius,
            top + r1 * stem_radius * 0.70, top + r0 * stem_radius * 0.70,
        ));
    }

    // Лист состоит из двух половин с приподнятой центральной жилкой.
    // Секции обеспечивают плавный изгиб вверх у основания и вниз у кончика.
    let leaf_count = 15usize;
    for i in 0..leaf_count {
        let root_t = 0.09 + i as f32 * 0.052;
        let root = base + (top - base) * root_t;
        let angle = lean_angle + i as f32 * 2.39996 + rng.random_range(-0.19..0.19);
        let side = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let across = Vec3::new(-side.y, side.x, 0.0);
        let length = height * rng.random_range(0.34..0.47);
        let max_half_width = length * rng.random_range(0.125..0.165);
        let droop = rng.random_range(0.35..0.48);
        let sections = 12usize;
        let mut previous: Option<(Vec3, Vec3, Vec3)> = None;
        for j in 0..=sections {
            let t = j as f32 / sections as f32;
            let center = root + side * (length * t)
                + Vec3::Z * (length * (0.40 * t - droop * t * t));
            let width = max_half_width * (PI * t).sin().max(0.0).powf(0.72);
            let width = if j == 0 { max_half_width * 0.10 } else { width };
            let ridge = center + Vec3::Z * (width * 0.15);
            let left = center - across * width;
            let right = center + across * width;
            if let Some((old_left, old_ridge, old_right)) = previous {
                for tri in [
                    [old_left, old_ridge, ridge], [old_left, ridge, left],
                    [old_ridge, old_right, right], [old_ridge, right, ridge],
                ] {
                    green_faces.push(Polygon::triangle(tri[0], tri[1], tri[2]).oriented(Vec3::Z));
                    leaf_triangles.push(tri);
                }
            }
            previous = Some((left, ridge, right));
        }
    }

    // Два початка с толстыми объёмными телами и длинными обёрточными листьями.
    for i in 0..2usize {
        let stem_t = if i == 0 { 0.48 } else { 0.65 };
        let attachment = base + (top - base) * stem_t;
        let angle = lean_angle + 0.65 + i as f32 * PI;
        let outward = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let tangent = Vec3::new(-outward.y, outward.x, 0.0);
        let axis = (outward * 0.46 + Vec3::Z * 0.89).normalize();
        let normal = axis.cross(tangent).normalize();
        let cob_length = height * rng.random_range(0.17..0.20);
        let cob_radius = cob_length * rng.random_range(0.21..0.24);
        let cob_base = attachment + outward * (stem_radius * 1.6);
        let rings = 16usize;
        let sides = 16usize;
        let surface = |t: f32, a: f32, scale: f32| -> Vec3 {
            let profile = (PI * t).sin().max(0.0).powf(0.35);
            let radius = cob_radius * (0.20 + 0.80 * profile) * (1.0 - 0.12 * t) * scale;
            cob_base + axis * (cob_length * t)
                + (tangent * a.cos() + normal * a.sin()) * radius
        };
        for j in 0..rings {
            let t0 = j as f32 / rings as f32;
            let t1 = (j + 1) as f32 / rings as f32;
            for k in 0..sides {
                let a0 = TAU * k as f32 / sides as f32;
                let a1 = TAU * (k + 1) as f32 / sides as f32;
                let p0 = surface(t0, a0, 1.0);
                let p1 = surface(t0, a1, 1.0);
                let p2 = surface(t1, a1, 1.0);
                let p3 = surface(t1, a0, 1.0);
                for tri in [[p0, p1, p2], [p0, p2, p3]] {
                    cob_faces.push(Polygon::triangle(tri[0], tri[1], tri[2]));
                    cob_triangles.push(tri);
                }
            }
        }

        // Плотная обёртка: широкий непрерывный цилиндрический слой закрывает
        // основную часть початка. На верхушке видна лишь небольшая золотистая часть.
        // Радиус обёртки чуть больше радиуса початка, чтобы не было z-fighting.
        let husk_rings = 14usize;
        for j in 0..husk_rings {
            let t0 = 0.015 + 0.82 * j as f32 / husk_rings as f32;
            let t1 = 0.015 + 0.82 * (j + 1) as f32 / husk_rings as f32;
            for k in 0..sides {
                let a0 = TAU * k as f32 / sides as f32;
                let a1 = TAU * (k + 1) as f32 / sides as f32;
                let p0 = surface(t0, a0, 1.065);
                let p1 = surface(t0, a1, 1.065);
                let p2 = surface(t1, a1, 1.065);
                let p3 = surface(t1, a0, 1.065);
                for tri in [[p0, p1, p2], [p0, p2, p3]] {
                    husk_faces.push(Polygon::triangle(tri[0], tri[1], tri[2]));
                    husk_triangles.push(tri);
                }
            }
        }
        // Заострённые края отдельных листьев обёртки выступают над початком.
        for k in 0..6usize {
            let a = TAU * k as f32 / 6.0;
            let root_l = surface(0.61, a - 0.45, 1.085);
            let root_r = surface(0.61, a + 0.45, 1.085);
            let mid_l = surface(0.79, a - 0.27, 1.12);
            let mid_r = surface(0.79, a + 0.27, 1.12);
            let tip = surface(0.91 + rng.random_range(-0.025..0.025), a, 1.18);
            for tri in [[root_l, root_r, mid_r], [root_l, mid_r, mid_l], [mid_l, mid_r, tip]] {
                husk_faces.push(Polygon::triangle(tri[0], tri[1], tri[2]));
                husk_triangles.push(tri);
            }
        }
        // Небольшой пучок шелковистых нитей на кончике початка.
        let silk_start = cob_base + axis * (cob_length * 0.95);
        for k in 0..7usize {
            let a = TAU * k as f32 / 7.0;
            let radial = tangent * a.cos() + normal * a.sin();
            let end = silk_start + axis * (cob_length * rng.random_range(0.10..0.18))
                + radial * (cob_radius * 0.30);
            silk_faces.push(Polygon::quad(
                silk_start - tangent * 0.0015,
                silk_start + tangent * 0.0015,
                end + tangent * 0.0005,
                end - tangent * 0.0005,
            ));
        }
    }

    // Метёлка: центральный стержень и боковые ветви с ответвлениями.
    let tassel_height = height * 0.20;
    let mut add_tassel = |start: Vec3, end: Vec3, width: f32| {
        let axis = (end - start).normalize();
        let cross = axis.cross(Vec3::Y);
        let cross = if cross.length_squared() < 0.001 { Vec3::X } else { cross.normalize() };
        tassel_faces.push(Polygon::quad(
            start - cross * width, start + cross * width,
            end + cross * width * 0.25, end - cross * width * 0.25,
        ));
        tassel_segments.push((start, end));
    };
    add_tassel(top, top + Vec3::Z * tassel_height, 0.004);
    for i in 0..13usize {
        let angle = TAU * i as f32 / 13.0 + rng.random_range(-0.14..0.14);
        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let start = top + Vec3::Z * (tassel_height * rng.random_range(0.10..0.42));
        let joint = start + radial * (height * rng.random_range(0.055..0.080))
            + Vec3::Z * (tassel_height * 0.35);
        let end = joint + radial * (height * rng.random_range(0.045..0.075))
            + Vec3::Z * (tassel_height * rng.random_range(0.12..0.30));
        add_tassel(start, joint, 0.0035);
        add_tassel(joint, end, 0.002);
        for branch in [-1.0f32, 1.0] {
            let twig_end = joint + radial * (height * 0.018)
                + Vec3::new(-radial.y, radial.x, 0.0) * (branch * height * 0.018)
                + Vec3::Z * (tassel_height * 0.17);
            add_tassel(joint, twig_end, 0.0015);
        }
    }

    // Синтетическое облако: точки на стебле, листьях, початках, обёртках и метёлке.
    let pts = g.tuft_cloud_points.clamp(1200, 2400);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);
    let stem_points = pts * 18 / 100;
    let leaf_points = pts * 51 / 100;
    let cob_points = pts * 9 / 100;
    let husk_points = pts * 17 / 100;
    for _ in 0..stem_points {
        let t = rng.random_range(0.0..1.0);
        let a = rng.random_range(0.0..TAU);
        let center = base + (top - base) * t;
        let r = stem_radius * (1.0 - 0.30 * t);
        cloud.push(center + Vec3::new(a.cos() * r, a.sin() * r, 0.0));
    }
    // Равномерная выборка внутри выбранного треугольника.
    let sample_tri = |tri: [Vec3; 3], u: f32, v: f32| -> Vec3 {
        tri[0] * (1.0 - u) + tri[1] * (u * (1.0 - v)) + tri[2] * (u * v)
    };
    for _ in 0..leaf_points {
        let idx = rng.random_range(0..leaf_triangles.len());
        let u = rng.random_range(0.0f32..1.0).sqrt();
        let v = rng.random_range(0.0f32..1.0);
        cloud.push(sample_tri(leaf_triangles[idx], u, v));
    }
    for _ in 0..cob_points {
        let idx = rng.random_range(0..cob_triangles.len());
        let u = rng.random_range(0.0f32..1.0).sqrt();
        let v = rng.random_range(0.0f32..1.0);
        cloud.push(sample_tri(cob_triangles[idx], u, v));
    }
    for _ in 0..husk_points {
        let idx = rng.random_range(0..husk_triangles.len());
        let u = rng.random_range(0.0f32..1.0).sqrt();
        let v = rng.random_range(0.0f32..1.0);
        cloud.push(sample_tri(husk_triangles[idx], u, v));
    }
    while cloud.len() < pts {
        let idx = rng.random_range(0..tassel_segments.len());
        let (start, end) = tassel_segments[idx];
        cloud.push(start.lerp(end, rng.random_range(0.0..1.0)));
    }

    let part = Part::new("кукуруза", g.color, green_faces, true, cloud)
        .child(Part::new("обёртки початков", Color::srgb(0.25, 0.43, 0.12), husk_faces, true, Vec::new()))
        .child(Part::new("початки", Color::srgb(0.86, 0.70, 0.25), cob_faces, true, Vec::new()))
        .child(Part::new("шелковистые нити", Color::srgb(0.58, 0.40, 0.18), silk_faces, true, Vec::new()))
        .child(Part::new("метёлка", Color::srgb(0.72, 0.62, 0.30), tassel_faces, true, Vec::new()));
    let point_cloud = part.collect_cloud();
    GrassTuft {
        part,
        point_cloud,
        height: height + tassel_height,
        radius: g.tuft_radius.max(height * 0.43),
        blade_count: 1,
    }
}

/// Сгенерировать поле пучков травы вокруг центра (детерминированно от `seed`).
///
/// Пучки расставляются в круге радиуса [`GrassConfig::field_radius`], не
/// перекрывая друг друга. Проверка на пересечение идёт через равномерную
/// сетку, поэтому тысяча пучков расставляется быстро (O(n·опытов), не O(n²)).
pub fn generate_field(config: &PlantConfig, seed: Seed) -> Vec<PlacedTuft> {
    use std::collections::HashMap;
    use std::f32::consts::TAU;

    let mut rng = seed.with_label("field").rng();
    let g = &config.grass;
    let count = rng.random_range(g.tufts_min..=g.tufts_max);

    let mut tufts: Vec<PlacedTuft> = Vec::with_capacity(count);
    // Минимальный зазор между центрами пучков.
    let min_gap = (g.tuft_radius.max(0.1) * 0.75) + g.tuft_radius * 0.5;
    // Размер ячейки сетки: два центра, оказавшиеся ближе `min_gap`, гарантированно
    // лежат в соседних (±1) ячейках — хватает окрестности 3×3.
    let cell = min_gap;

    let cell_of = |p: Vec2| -> (i32, i32) {
        let x = (p.x.div_euclid(cell)) as i32;
        let y = (p.y.div_euclid(cell)) as i32;
        (x, y)
    };
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(count);

    for i in 0..count {
        for _attempt in 0..24 {
            let angle = rng.random_range(0.0..TAU);
            let dist = rng.random_range(0.0f32..1.0).sqrt() * g.field_radius;
            let position = Vec2::new(angle.cos() * dist, angle.sin() * dist);

            // Не наезжаем на уже поставленные пучки (только в соседних ячейках).
            let (cx, cy) = cell_of(position);
            let mut ok = true;
            'buckets: for by in (cy - 1)..=(cy + 1) {
                for bx in (cx - 1)..=(cx + 1) {
                    if let Some(indices) = grid.get(&(bx, by)) {
                        for &idx in indices {
                            if position.distance(tufts[idx].position) < min_gap {
                                ok = false;
                                break 'buckets;
                            }
                        }
                    }
                }
            }
            if !ok {
                continue;
            }

            let tuft = generate_tuft(config, seed.child(i as u64 + 1));
            let idx = tufts.len();
            tufts.push(PlacedTuft {
                position,
                rotation: rng.random_range(0.0..TAU),
                tuft,
            });
            grid.entry(cell_of(position)).or_default().push(idx);
            break;
        }
    }
    tufts
}
