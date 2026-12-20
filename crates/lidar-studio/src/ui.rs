use super::*;
use bevy::ui::UiScale;
pub const LEFT: f32 = 272.;
pub const RIGHT: f32 = 284.;
pub const TOP: f32 = 62.;
pub const BOTTOM: f32 = 106.;
const PANEL: u32 = 0x0d1824;
const TEXT: u32 = 0xe0edf7;
const MUTED: u32 = 0x8faabd;
const MINT: u32 = 0x55e3bf;
const GOLD: u32 = 0xffbf68;
const TILE: u32 = 0x1b3042;
const ACTIVE: u32 = 0x16453f;
const LINE: u32 = 0x22384a;
const CLEAR: u32 = 0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum A {
    None,
    Page(i32),
    Preset(usize),
    SeedEdit,
    Random,
    Reload,
    Render(usize),
    Layer(usize),
    Camera(usize),
    Fit,
    Path,
    Kind(i32),
    Frames(i32),
    Height(i32),
    New,
    Clear,
    Add,
    Record,
    Delete,
    Aim,
    Select(i32),
    Y(i32),
    Rays,
    Sphere,
    Density,
    Step(i32),
    Auto,
    H(i32),
    V(i32),
    Noise(i32),
    Extent(i32),
    Scatter(i32),
    Mirror(i32),
    Gap(i32),
    Budget(i32),
    Play,
    Prev,
    Next,
    Seek,
    Speed,
    One,
    Sum,
    Save,
    Export,
    Format,
}
#[derive(Clone, PartialEq)]
pub struct Tile {
    pub rect: Rect,
    pub action: A,
    bg: u32,
    fg: u32,
    size: f32,
    value: String,
    center: bool,
}
#[derive(Default)]
pub struct Layout(pub Vec<Tile>);
impl Layout {
    fn item(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bg: u32,
        fg: u32,
        size: f32,
        value: impl Into<String>,
        action: A,
        center: bool,
    ) {
        self.0.push(Tile {
            rect: Rect::new(x, y, x + w, y + h),
            bg,
            fg,
            size,
            value: value.into(),
            action,
            center,
        });
    }
    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.item(x, y, w, h, color, TEXT, 1., "", A::None, false)
    }
    fn label(&mut self, x: f32, y: f32, w: f32, fg: u32, size: f32, t: impl Into<String>) {
        self.item(x, y, w, 24., CLEAR, fg, size, t, A::None, false)
    }
    fn btn(&mut self, x: f32, y: f32, w: f32, text: impl Into<String>, a: A, on: bool) {
        self.item(
            x,
            y,
            w,
            30.,
            if on { ACTIVE } else { TILE },
            if on { MINT } else { TEXT },
            14.,
            text,
            a,
            true,
        )
    }
    fn step(&mut self, x: f32, y: f32, label: &str, value: impl Into<String>, a: fn(i32) -> A) {
        self.label(x, y + 3., 130., MUTED, 14., label);
        self.btn(x + 126., y, 28., "−", a(-1), false);
        self.item(
            x + 155.,
            y,
            66.,
            30.,
            CLEAR,
            TEXT,
            14.,
            value,
            A::None,
            true,
        );
        self.btn(x + 222., y, 28., "+", a(1), false);
    }
}
pub fn dims(window: &Window) -> (f32, f32, f32) {
    let scale = (window.height() / 930.).min(window.width() / 1340.);
    (window.width() / scale, window.height() / scale, scale)
}
pub fn timeline(w: f32) -> (f32, f32) {
    (LEFT + 44., w - RIGHT - 44.)
}
pub fn layout(s: &Studio, w: f32, h: f32, counts: &view::Counts) -> Layout {
    use A::*;
    let mut u = Layout::default();
    let b = h - BOTTOM;
    let x = w - RIGHT + 16.;
    u.panel(0., 0., w, TOP, PANEL);
    u.panel(0., TOP, LEFT, b - TOP, PANEL);
    u.panel(w - RIGHT, TOP, RIGHT, b - TOP, PANEL);
    u.panel(0., b, w, BOTTOM, PANEL);
    u.panel(0., TOP - 1., w, 1., LINE);
    u.panel(0., b, w, 1., LINE);
    for i in 0..3 {
        u.panel(
            19. + i as f32 * 6.,
            18. + i as f32 * 7.,
            22.,
            4.,
            if i == 1 { GOLD } else { MINT },
        )
    }
    u.label(64., 18., 192., TEXT, 22., "LiDAR Studio");
    for (i, name) in ["Модель", "Облако", "Снимок"].iter().enumerate() {
        u.btn(
            LEFT + 16. + i as f32 * 102.,
            16.,
            97.,
            *name,
            Render(i),
            s.render == i,
        );
    }
    u.btn(w - 465., 16., 165., "Сохранить план", Save, false);
    u.btn(
        w - 287.,
        16.,
        77.,
        if s.format_ply { "PLY" } else { "XYZ" },
        Format,
        false,
    );
    u.item(
        w - 199.,
        14.,
        180.,
        34.,
        MINT,
        PANEL,
        15.,
        "Экспорт снимка",
        Export,
        true,
    );
    u.label(18., 78., 152., MINT, 13., "ТЕРРИТОРИЯ");
    u.btn(151., 75., 27., "‹", Page(-1), false);
    u.label(
        187.,
        78.,
        42.,
        TEXT,
        13.,
        format!("{} / {}", s.page + 1, s.presets.len().div_ceil(7)),
    );
    u.btn(228., 75., 27., "›", Page(1), false);
    for (i, p) in s.presets.iter().enumerate().skip(s.page * 7).take(7) {
        let y = 116. + (i % 7) as f32 * 34.;
        let on = i == s.selected;
        let title = if p.name.chars().count() > 28 {
            format!("{}…", p.name.chars().take(27).collect::<String>())
        } else {
            p.name.clone()
        };
        u.item(
            14.,
            y,
            244.,
            31.,
            if on { ACTIVE } else { PANEL },
            if on { MINT } else { TEXT },
            14.,
            title,
            Preset(i),
            false,
        );
        if on {
            u.panel(14., y + 6., 3., 19., MINT)
        }
    }
    u.label(18., 365., 55., MUTED, 14., "Seed");
    u.btn(
        65.,
        361.,
        111.,
        s.edit
            .as_ref()
            .map(|v| format!("{v}|"))
            .unwrap_or_else(|| s.seed.to_string()),
        SeedEdit,
        s.edit.is_some(),
    );
    u.btn(182., 361., 74., "Новый", Random, false);
    u.btn(
        16.,
        402.,
        240.,
        if s.busy() {
            "Загрузка…"
        } else {
            "Пересоздать сцену"
        },
        Reload,
        false,
    );
    u.panel(16., 449., 240., 1., LINE);
    u.label(18., 461., 210., MINT, 13., "СЛОИ СЦЕНЫ");
    for i in 0..5 {
        let y = 496. + i as f32 * 34.;
        u.panel(
            19.,
            y + 8.,
            10.,
            10.,
            if s.layers[i] { COLORS[i] } else { LINE },
        );
        u.item(
            36.,
            y,
            157.,
            28.,
            PANEL,
            TEXT,
            14.,
            LAYERS[i],
            Layer(i),
            false,
        );
        u.item(
            196.,
            y,
            60.,
            27.,
            if s.layers[i] { ACTIVE } else { TILE },
            if s.layers[i] { MINT } else { MUTED },
            12.,
            if s.layers[i] { "ВКЛ" } else { "ВЫКЛ" },
            Layer(i),
            true,
        );
    }
    u.panel(16., 674., 240., 1., LINE);
    u.label(18., 685., 222., MINT, 13., "КАМЕРА");
    for (i, name) in ["Орбита", "Полёт", "Сканер"].iter().enumerate() {
        u.btn(
            16. + i as f32 * 82.,
            720.,
            78.,
            *name,
            Camera(i),
            s.rig.mode == i,
        )
    }
    u.btn(LEFT + 18., TOP + 16., 103., "Вся сцена", Fit, false);
    u.btn(LEFT + 129., TOP + 16., 115., "Маршрут", Path, s.show_path);
    u.btn(LEFT + 253., TOP + 16., 145., "Новый маршрут", New, false);
    u.btn(
        LEFT + 406.,
        TOP + 16.,
        123.,
        "С нуля",
        Clear,
        s.controls.is_empty(),
    );
    let name = s
        .presets
        .get(s.selected)
        .map(|m| m.name.as_str())
        .unwrap_or("Нет пресетов");
    u.item(
        LEFT + 16.,
        b - 82.,
        (w - LEFT - RIGHT - 32.).max(10.),
        32.,
        PANEL,
        TEXT,
        15.,
        format!(
            "{}    /    {}    /    {}",
            name,
            KINDS[s.kind],
            s.msg.chars().take(50).collect::<String>()
        ),
        None,
        false,
    );
    let tip = if s.add {
        "Щёлкните по поверхности, чтобы поставить узел. Esc — отмена"
    } else {
        match s.rig.mode {
            1 => "ПКМ — осмотр     WASD — движение     Q/E — высота     Shift — ускорение",
            2 => "Вид от сканера     Стрелки — кадры     Tab — сменить камеру",
            _ => "ЛКМ — поворот / узел     Shift + узел — высота     ПКМ — сдвиг     Колесо — зум",
        }
    };
    u.label(LEFT + 24., b - 39., w - LEFT - RIGHT - 48., MUTED, 14., tip);
    u.label(x, 75., 208., MINT, 13., "ТРАЕКТОРИЯ");
    u.btn(x, 107., 33., "‹", Kind(-1), false);
    u.item(
        x + 37.,
        107.,
        176.,
        30.,
        ACTIVE,
        MINT,
        15.,
        KINDS[s.kind],
        Kind(1),
        true,
    );
    u.btn(x + 217., 107., 33., "›", Kind(1), false);
    u.step(x, 145., "Кадров", s.path.len().to_string(), Frames);
    u.step(x, 181., "Над сценой", format!("{:.0} м", s.height), Height);
    u.btn(x, 219., 120., "+ Узел", Add, s.add);
    u.btn(x + 126., 219., 124., "Из камеры", Record, false);
    u.btn(x, 255., 120., "Удалить узел", Delete, false);
    u.btn(x + 126., 255., 124., "В центр", Aim, s.aim);
    u.step(
        x,
        291.,
        "Узел",
        format!(
            "{}/{}",
            (s.active + 1).min(s.controls.len()),
            s.controls.len()
        ),
        Select,
    );
    u.step(
        x,
        327.,
        "Высота узла",
        s.controls
            .get(s.active)
            .map(|p| format!("{:.1}", p.position.y))
            .unwrap_or_default(),
        Y,
    );
    u.panel(x, 368., 250., 1., LINE);
    u.label(x, 375., 180., MINT, 13., "СКАНЕР");
    u.btn(
        x,
        405.,
        120.,
        if s.sampling.rays {
            "Лучи"
        } else {
            "Проекция"
        },
        Rays,
        s.sampling.rays,
    );
    u.btn(
        x + 126.,
        405.,
        124.,
        if s.sampling.sphere {
            "Сфера 360°"
        } else {
            "Сектор"
        },
        Sphere,
        s.sampling.sphere,
    );
    u.btn(
        x,
        442.,
        120.,
        if s.density.is_some() {
            "Автошаг"
        } else {
            "Ручной шаг"
        },
        Density,
        s.density.is_some(),
    );
    u.btn(
        x + 126.,
        442.,
        124.,
        if s.auto {
            "Авто-FOV"
        } else {
            "Фикс. FOV"
        },
        Auto,
        s.auto,
    );
    let c = s.fixed();
    let m = s.sampling;
    u.step(
        x,
        480.,
        if s.density.is_some() {
            "Точек / м²"
        } else {
            "Шаг на 10 м"
        },
        format!("{:.2}", s.density.unwrap_or(c.sample_step)),
        Step,
    );
    u.step(
        x,
        516.,
        "FOV горизонт.",
        format!(
            "{:.0}°",
            if m.sphere {
                360.
            } else {
                c.horizontal_fov.to_degrees()
            }
        ),
        H,
    );
    u.step(
        x,
        552.,
        "FOV вертик.",
        format!(
            "{:.0}°",
            if m.sphere {
                180.
            } else {
                c.vertical_fov.to_degrees()
            }
        ),
        V,
    );
    u.step(
        x,
        588.,
        "Лучей, тыс.",
        format!("{}", m.ray_budget / 1000),
        Budget,
    );
    u.step(
        x,
        624.,
        "Просветы крон",
        format!("{:.0}%", m.transmission * 100.),
        Gap,
    );
    u.step(
        x,
        660.,
        "Шум",
        format!("{:.2}%", c.noise_probability * 100.),
        Noise,
    );
    u.step(
        x,
        696.,
        "Амплитуда",
        format!("{:.1} м", c.noise_extent),
        Extent,
    );
    u.step(
        x,
        732.,
        "Рассеяние",
        format!("{:.0}%", m.scatter * 100.),
        Scatter,
    );
    u.step(
        x,
        768.,
        "Отражения",
        format!("{:.0}%", m.reflection * 100.),
        Mirror,
    );
    u.label(18., b + 13., 200., MUTED, 13., "ВОСПРОИЗВЕДЕНИЕ");
    u.btn(16., b + 50., 41., "‹", Prev, false);
    u.item(
        64.,
        b + 50.,
        130.,
        30.,
        MINT,
        PANEL,
        14.,
        if s.running { "Пауза" } else { "Пуск" },
        Play,
        true,
    );
    u.btn(201., b + 50., 41., "›", Next, false);
    let (l, r) = timeline(w);
    u.label(
        l,
        b + 12.,
        160.,
        TEXT,
        14.,
        format!(
            "Кадр   {} / {}",
            (s.frame + 1).min(s.path.len()),
            s.path.len()
        ),
    );
    u.btn(
        l + 150.,
        b + 9.,
        95.,
        format!("{:.0} кадр/с", s.speed),
        Speed,
        false,
    );
    u.btn(r - 240., b + 9., 115., "Снять кадр", One, false);
    u.btn(
        r - 118.,
        b + 9.,
        118.,
        if s.composite {
            "Накопление"
        } else {
            "Один кадр"
        },
        Sum,
        s.composite,
    );
    u.item(
        l - 6.,
        b + 44.,
        r - l + 12.,
        43.,
        PANEL,
        TEXT,
        1.,
        "",
        Seek,
        true,
    );
    u.panel(l, b + 64., r - l, 3., LINE);
    let span = (s.path.len().saturating_sub(1)).max(1) as f32;
    let pos = l + (r - l) * s.frame as f32 / span;
    u.panel(l, b + 64., pos - l, 3., MINT);
    for i in 0..s.path.len() {
        u.panel(
            l + (r - l) * i as f32 / span - 1.,
            b + 59.,
            3.,
            13.,
            if s.cache[i].is_some() { MINT } else { MUTED },
        )
    }
    u.panel(pos - 3., b + 53., 7., 25., GOLD);
    u.label(x, b + 12., 230., MUTED, 13., "ТОЧЕК В СНИМКЕ");
    u.label(x, b + 41., 225., TEXT, 23., counts.0.to_string());
    u.label(
        x,
        b + 71.,
        247.,
        GOLD,
        13.,
        format!(
            "Шумовых   {}    /    Снято   {}",
            counts.1,
            s.cache.iter().flatten().count()
        ),
    );
    u
}

#[derive(Default)]
pub struct Pool(Vec<(Entity, Entity, Tile)>);
fn node(tile: &Tile) -> Node {
    let r = tile.rect;
    Node {
        position_type: PositionType::Absolute,
        left: px(r.min.x),
        top: px(r.min.y),
        width: px(r.width()),
        height: px(r.height()),
        align_items: AlignItems::Center,
        justify_content: if tile.center {
            JustifyContent::Center
        } else {
            JustifyContent::FlexStart
        },
        padding: UiRect::left(px(if tile.action != A::None && !tile.center {
            10.
        } else {
            0.
        })),
        border_radius: BorderRadius::all(px(if tile.action == A::None { 0. } else { 6. })),
        ..default()
    }
}
pub fn draw(
    mut cmd: Commands,
    s: Res<Studio>,
    counts: Res<view::Counts>,
    win: Single<&Window>,
    mut scale: ResMut<UiScale>,
    assets: Res<AssetServer>,
    mut pool: Local<Pool>,
) {
    let (w, h, k) = dims(&win);
    if !k.is_finite() || k <= 0. {
        return;
    }
    if scale.0 != k {
        scale.0 = k
    }
    let mouse = win.cursor_position().unwrap_or(Vec2::NEG_ONE) / k;
    let font = assets.load("fonts/Roboto-Regular.ttf");
    let list = layout(&s, w, h, &counts);
    while pool.0.len() > list.0.len() {
        cmd.entity(pool.0.pop().unwrap().0).despawn();
    }
    for (i, mut t) in list.0.into_iter().enumerate() {
        if t.action != A::None && t.rect.contains(mouse) {
            t.bg = 0x346076;
            t.fg = 0xffffff
        }
        if pool.0.get(i).is_some_and(|(_, _, old)| *old == t) {
            continue;
        }
        let bg = BackgroundColor(if t.bg == CLEAR {
            Color::NONE
        } else {
            rgb(t.bg)
        });
        let txt = (
            Text::new(t.value.clone()),
            TextColor(rgb(t.fg)),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(t.size),
                ..default()
            },
        );
        if let Some((parent, child, old)) = pool.0.get_mut(i) {
            cmd.entity(*parent).insert((node(&t), bg));
            cmd.entity(*child).insert(txt);
            *old = t;
        } else {
            let parent = cmd.spawn((node(&t), bg, GlobalZIndex(i as i32 + 1))).id();
            let child = cmd.spawn((txt, ChildOf(parent))).id();
            pool.0.push((parent, child, t));
        }
    }
}
