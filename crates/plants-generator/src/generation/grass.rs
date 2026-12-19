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

use generation_core::geometry::{Polygon, n_gon_polygon};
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

    // Тёмная центральная часть корзинки.
    let disk_radius = flower_radius * 0.55;

    let angle_step = std::f32::consts::TAU / petals as f32;
    let radial = |angle: f32| flower_right * angle.cos() + flower_up * angle.sin();
    let rim: Vec<_> = (0..petals)
        .map(|i| flower_center + radial(i as f32 * angle_step) * disk_radius)
        .collect();

    for i in 0..petals {
        let left = rim[i];
        let right = rim[(i + 1) % petals];
        let tip = flower_center + radial((i as f32 + 0.5) * angle_step) * flower_radius;

        // Диск и лепесток имеют общее ребро.
        brown_faces.push(Polygon::triangle(flower_center, left, right));
        yellow_faces.push(Polygon::triangle(right, left, tip));
    }

    // Облако точек подсолнуха повторяет форму растения:
    // стебель, крупные листья и цветочную корзинку.
    let pts = g.tuft_cloud_points.clamp(16, 128);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);

    // Примерно треть точек — вдоль стебля.
    let stem_points = pts / 4;

    for _ in 0..stem_points {
        let t: f32 = rng.random_range(0.0..1.0);
        let center = base + (top - base) * t;

        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let dist = rng.random_range(0.0..stem_half_width);

        cloud.push(
            center
                + Vec3::new(
                    angle.cos() * dist,
                    angle.sin() * dist,
                    0.0,
                ),
        );
    }

    // Примерно треть точек — по крупным листьям.
    let leaf_points = pts / 3;

    for _ in 0..leaf_points {
        let leaf_index = rng.random_range(0..sunflower_leaves.len());

    let (center, side, across, leaf_length, leaf_max_half_width) =
        sunflower_leaves[leaf_index];
            let along = rng.random_range(0.05..1.0);
            let width_factor = (std::f32::consts::PI * along).sin();

            let leaf_half_width = leaf_max_half_width * width_factor;
            let sideways = rng.random_range(-leaf_half_width..leaf_half_width);

            cloud.push(
                center
                    + side * (leaf_length * along)
                    + across * sideways
                    - Vec3::Z * (leaf_length * 0.05 * along),
            );
        }

    // Оставшиеся точки — по всей площади цветочной корзинки.
    // У треугольников диска и лепестков общее основание. Отношение
    // их площадей определяется расстоянием от основания до вершины.
    let disk_apothem = disk_radius * (angle_step * 0.5).cos();
    while cloud.len() < pts {
        let sector = rng.random_range(0..petals);
        let faces = if rng.random::<f32>() < disk_apothem / flower_radius {
            &brown_faces
        } else {
            &yellow_faces
        };
        let vertices = faces[sector].points();
        let along_edge = rng.random::<f32>();
        let across_face = rng.random::<f32>().sqrt();
        cloud.push(vertices[0].lerp(vertices[1].lerp(vertices[2], along_edge), across_face));
    }

    let part = Part::new(
        "подсолнух",
        g.color,
        green_faces,
        true,
        cloud,
    )
    .child(Part::new(
        "сердцевина",
        Color::srgb(0.22, 0.12, 0.05),
        brown_faces,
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

#[test]
fn sunflower_petals_share_disk_edges() {
    let seed = Seed::new(0);
    let config = super::preset::resolve(PlantPreset::Sunflower, seed);
    let tuft = generate_sunflower_tuft(&config, seed);
    let disk = &tuft.part.children[0].faces;
    let petals = &tuft.part.children[1].faces;

    assert_eq!(disk.len(), 18);
    assert_eq!(petals.len(), disk.len());
    for (sector, petal) in disk.iter().zip(petals) {
        let center = sector.points()[0];
        let left = sector.points()[1];
        let right = sector.points()[2];
        assert_eq!(&petal.points()[..2], &[right, left]);
        assert!(sector.normal().dot(petal.normal()) > 0.99);
        let edge = right - left;
        let inward = edge.cross(center - left);
        let outward = edge.cross(petal.points()[2] - left);
        assert!(inward.dot(outward) < 0.0);
    }
}

/// Два поперечных сечения и сужения к обоим концам початка.
fn add_corn_cob(
    faces: &mut Vec<Polygon>,
    cloud: &mut Vec<Vec3>,
    base: Vec3,
    tip: Vec3,
    radius: f32,
    rng: &mut impl RngExt,
) {
    const LOWER: f32 = 0.15;
    const UPPER: f32 = 0.75;
    let ring = n_gon_polygon(8, radius, tip - base, Vec3::X);
    let section = |i: usize| {
        let offset = ring.points()[i % ring.len()];
        (
            base.lerp(tip, LOWER) + offset,
            base.lerp(tip, UPPER) + offset * 0.8,
        )
    };

    for i in 0..ring.len() {
        let (lo_a, hi_a) = section(i);
        let (lo_b, hi_b) = section(i + 1);
        faces.push(Polygon::triangle(base, lo_b, lo_a));
        faces.push(Polygon::quad(lo_a, lo_b, hi_b, hi_a));
        faces.push(Polygon::triangle(hi_a, hi_b, tip));
    }

    // Точки на тех же гранях с учётом наклона оси початка.
    for _ in 0..12 {
        let i = rng.random_range(0..ring.len());
        let (lo_a, hi_a) = section(i);
        let (lo_b, hi_b) = section(i + 1);
        let v = rng.random_range(0.0..1.0);
        let lo = lo_a.lerp(lo_b, v);
        let hi = hi_a.lerp(hi_b, v);
        let t = rng.random_range(0.0..1.0);
        cloud.push(if t < LOWER {
            base.lerp(lo, t / LOWER)
        } else if t < UPPER {
            lo.lerp(hi, (t - LOWER) / (UPPER - LOWER))
        } else {
            hi.lerp(tip, (t - UPPER) / (1.0 - UPPER))
        });
    }
}

#[test]
fn corn_cob_is_closed_and_points_lie_on_its_surface() {
    let mut faces = Vec::new();
    let mut cloud = Vec::new();
    let tip = Vec3::new(0.07, 0.02, 0.25);
    add_corn_cob(
        &mut faces,
        &mut cloud,
        Vec3::ZERO,
        tip,
        0.04,
        &mut Seed::new(1).rng(),
    );

    assert_eq!(cloud.len(), 12);
    for face in &faces {
        let p = face.points();
        assert!(face.normal().dot(p[0] - tip * 0.5) > 0.0);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            assert!(faces.iter().any(|other| {
                let q = other.points();
                (0..q.len()).any(|j| q[j] == b && q[(j + 1) % q.len()] == a)
            }));
        }
    }
    for point in cloud {
        let distance = faces
            .iter()
            .map(|face| face.normal().dot(point - face.points()[0]))
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(distance.abs() < 1e-6);
    }
}

/// Сгенерировать кукурузу: высокий прочный стебель,
/// широкие листья, початки и верхушечная метёлка.
fn generate_corn_tuft(config: &PlantConfig, seed: Seed) -> GrassTuft {
    let mut rng = seed.with_label("corn_tuft").rng();
    let g = &config.grass;

    let height = rng.random_range(g.tuft_height_min..=g.tuft_height_max);

    let mut green_faces: Vec<Polygon> = Vec::new();
    let mut cob_faces: Vec<Polygon> = Vec::new();
    let mut tassel_faces: Vec<Polygon> = Vec::new();

    let base = Vec3::ZERO;

    // Небольшой естественный наклон растения.
    let lean_angle = rng.random_range(0.0..std::f32::consts::TAU);
    let lean = g.blade_bend * height * 0.05;

    let top = Vec3::new(
        lean_angle.cos() * lean,
        lean_angle.sin() * lean,
        height,
    );

    // Стебель делаем крестом из двух плоскостей,
    // чтобы он выглядел объёмнее с разных направлений.
    let stem_half_width = g.blade_width * 0.22;

    for dir in [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    ] {
        let b0 = base - dir * stem_half_width;
        let b1 = base + dir * stem_half_width;
        let t0 = top + dir * stem_half_width * 0.72;
        let t1 = top - dir * stem_half_width * 0.72;

        green_faces.push(
            Polygon::quad(b0, b1, t0, t1)
                .oriented(Vec3::Z),
        );
    }

    // Сохраняем геометрию листьев для облака точек.
    let mut corn_leaves: Vec<(Vec3, Vec3, Vec3, f32, f32)> = Vec::new();

    // Широкие длинные листья кукурузы располагаются
    // попеременно вдоль большей части стебля.
    let leaf_count = 14usize;

    for i in 0..leaf_count {
        let t = 0.12 + i as f32 * 0.072;
        let center = base + (top - base) * t;

        let angle =
            lean_angle + i as f32 * 2.45 + rng.random_range(-0.18..0.18);

        let side = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let across = Vec3::new(-side.y, side.x, 0.0);

        let leaf_length = height * rng.random_range(0.28..0.38);
        let leaf_half_width = leaf_length * rng.random_range(0.055..0.075);

        // Лист состоит из двух соединённых сегментов:
        // широкий у основания и постепенно сужающийся к кончику.
        let mid = center
            + side * (leaf_length * 0.55)
            + Vec3::Z * (leaf_length * 0.06);

        let tip = center
            + side * leaf_length
            - Vec3::Z * (leaf_length * rng.random_range(0.03..0.08));

        let base_half_width = leaf_half_width * 0.38;
        let mid_half_width = leaf_half_width;
        let tip_half_width = leaf_half_width * 0.08;

        // Первая половина листа.
        green_faces.push(
            Polygon::quad(
                center - across * base_half_width,
                center + across * base_half_width,
                mid + across * mid_half_width,
                mid - across * mid_half_width,
            )
            .oriented(Vec3::Z),
        );

        // Вторая половина постепенно сужается к кончику.
        green_faces.push(
            Polygon::quad(
                mid - across * mid_half_width,
                mid + across * mid_half_width,
                tip + across * tip_half_width,
                tip - across * tip_half_width,
            )
            .oriented(Vec3::Z),
        );

        corn_leaves.push((
            center,
            side,
            across,
            leaf_length,
            leaf_half_width,
        ));
    }

    // Початки. Располагаем их в средней и верхней части растения.
    let cob_count = 2usize;
    let mut corn_cobs = Vec::with_capacity(cob_count);

    for i in 0..cob_count {
        let t = if i == 0 { 0.48 } else { 0.64 };
        let center = base + (top - base) * t;

        let angle =
            lean_angle + 1.15 + i as f32 * 2.75;

        let outward = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let across = Vec3::new(-outward.y, outward.x, 0.0);

        let cob_length = height * rng.random_range(0.12..0.16);
        let cob_half_width = cob_length * rng.random_range(0.12..0.16);

        let cob_base =
            center + outward * (stem_half_width * 1.2);

        let cob_tip =
            cob_base
                + outward * (cob_length * 0.28)
                + Vec3::Z * (cob_length * 0.92);

        corn_cobs.push((cob_base, cob_tip, cob_half_width));

        // Зелёные листья-обёртки вокруг основания початка.
        let husk_length = cob_length * 1.15;

        let husk_tip =
            cob_base
                + outward * (husk_length * 0.42)
                + Vec3::Z * (husk_length * 0.90);

        green_faces.push(
            Polygon::triangle(
                cob_base - across * cob_half_width * 1.25,
                cob_base + across * cob_half_width * 1.25,
                husk_tip,
            )
            .oriented(Vec3::Z),
        );
    }

    // Верхушечная метёлка.
    let tassel_center = top;
    let tassel_height = height * 0.13;
    let tassel_branches = 9usize;

    for i in 0..tassel_branches {
        let angle =
            std::f32::consts::TAU * i as f32 / tassel_branches as f32;

        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);

        let branch_length =
            height * rng.random_range(0.055..0.095);

        let branch_tip =
            tassel_center
                + radial * branch_length
                + Vec3::Z * tassel_height
                    * rng.random_range(0.55..1.0);

        let tangent = Vec3::new(-radial.y, radial.x, 0.0);
        let half_width = g.blade_width * 0.08;

        tassel_faces.push(
            Polygon::quad(
                tassel_center - tangent * half_width,
                tassel_center + tangent * half_width,
                branch_tip + tangent * half_width * 0.25,
                branch_tip - tangent * half_width * 0.25,
            )
            .oriented(Vec3::Z),
        );
    }

    // Центральная веточка метёлки.
    let tassel_tip =
        tassel_center + Vec3::Z * tassel_height;

    tassel_faces.push(
        Polygon::quad(
            tassel_center - Vec3::X * g.blade_width * 0.08,
            tassel_center + Vec3::X * g.blade_width * 0.08,
            tassel_tip + Vec3::X * g.blade_width * 0.025,
            tassel_tip - Vec3::X * g.blade_width * 0.025,
        )
        .oriented(Vec3::Z),
    );

    // Облако точек кукурузы повторяет стебель, листья,
    // початки и верхушечную метёлку.
    let pts = g.tuft_cloud_points.clamp(64, 256);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(pts);

    // Стебель.
    let stem_points = pts / 3;

    for _ in 0..stem_points {
        let t = rng.random_range(0.0..1.0);
        let center = base + (top - base) * t;

        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let radius = rng.random_range(0.0..stem_half_width);

        cloud.push(
            center
                + Vec3::new(
                    angle.cos() * radius,
                    angle.sin() * radius,
                    0.0,
                ),
        );
    }

    // Широкие листья.
    let leaf_points = pts * 2 / 5;

    for _ in 0..leaf_points {
        let leaf_index = rng.random_range(0..corn_leaves.len());

        let (center, side, across, leaf_length, max_half_width) =
            corn_leaves[leaf_index];

        let along = rng.random_range(0.02..1.0);
        let width_factor = (std::f32::consts::PI * along).sin();
        let half_width = max_half_width * width_factor;

        let sideways = rng.random_range(-half_width..half_width);

        let vertical_curve =
            leaf_length * (0.10 * along - 0.18 * along * along);

        cloud.push(
            center
                + side * (leaf_length * along)
                + across * sideways
                + Vec3::Z * vertical_curve,
        );
    }

    for (base, tip, radius) in corn_cobs {
        add_corn_cob(&mut cob_faces, &mut cloud, base, tip, radius, &mut rng);
    }

    // Остаток точек — метёлка.
    while cloud.len() < pts {
        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);

        let t = rng.random_range(0.0..1.0);

        cloud.push(
            tassel_center
                + radial * (height * 0.075 * t)
                + Vec3::Z * (tassel_height * t),
        );
    }

    let part = Part::new(
        "кукуруза",
        g.color,
        green_faces,
        true,
        cloud,
    )
    .child(Part::new(
        "початки",
        Color::srgb(0.78, 0.62, 0.16),
        cob_faces,
        true,
        Vec::new(),
    ))
    .child(Part::new(
        "метёлка",
        Color::srgb(0.72, 0.62, 0.30),
        tassel_faces,
        true,
        Vec::new(),
    ));

    let point_cloud = part.collect_cloud();

    GrassTuft {
        part,
        point_cloud,
        height: height + tassel_height,
        radius: g.tuft_radius.max(height * 0.30),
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
