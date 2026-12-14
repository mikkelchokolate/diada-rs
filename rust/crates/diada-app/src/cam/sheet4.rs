use super::sheet::Sheet;
use super::*;
use egui::{Pos2, Rect, Sense, Vec2, emath::TSTransform};

const SIZE: Vec2 = vec2(2523., 1782.);
const BORDER: Stroke = Stroke {
    width: 1.7,
    color: INK,
};

fn rect(x: f32, y: f32, r: f32, b: f32) -> Rect {
    Rect::from_min_max(pos2(x, y), pos2(r, b))
}

fn frame(s: &mut Sheet, r: Rect) {
    s.path(
        vec![r.min, r.right_top(), r.max, r.left_bottom(), r.min],
        BORDER,
        false,
    );
}

fn data(s: &mut Sheet, spec: Spec) {
    let c = spec.cycle;
    let (kind, base) = match spec.follower {
        Follower::Rocker { arm } => ("II   Качающийся толкатель", format!("lт = {} мм", num(arm))),
        Follower::Translating { offset } => (
            "I   Поступательный толкатель",
            spec.manual
                .map(|v| v.0)
                .or(offset)
                .map_or_else(|| "Подбор e".into(), |e| format!("e = {} мм", num(e))),
        ),
    };
    let direction = if spec.clockwise {
        "по часовой стрелке"
    } else {
        "против часовой стрелки"
    };
    let mode = if spec.reversible {
        "с реверсом"
    } else {
        "без реверса"
    };
    s.text(
        pos2(88., 55.),
        Align2::LEFT_CENTER,
        "Кулачковый механизм",
        29.,
        INK,
    );
    s.text(pos2(88., 96.), Align2::LEFT_CENTER, kind, 21., TEAL);
    s.text(
        pos2(88., 127.),
        Align2::LEFT_CENTER,
        format!("Вращение {direction}, {mode}"),
        17.,
        INK,
    );
    let params = [
        format!(
            "n₁ = {} об/мин       hB = {} мм       {base}       [θ] = {}°",
            num(c.rpm),
            num(c.lift),
            num(spec.limit)
        ),
        format!(
            "φр = {}°       φу = {}°       φдв = {}°       φс = {}°       φбв = {}°",
            num(c.work().to_degrees()),
            num(c.rise),
            num(c.dwell),
            num(c.fall),
            num(360. - c.work().to_degrees())
        ),
    ];
    for (i, p) in params.into_iter().enumerate() {
        s.text(
            pos2(88., 160. + 29. * i as f32),
            Align2::LEFT_CENTER,
            p,
            17.,
            INK,
        );
    }
    for (y, leg, law) in [(220., "Удаление", c.up), (248., "Сближение", c.down)] {
        let k = if law.shape == Shape::Trapezoid {
            format!("      k = {}", fmt(law.ratio, 5))
        } else {
            String::new()
        };
        let fractions = if law.shape == Shape::Uniform {
            String::new()
        } else {
            format!(
                "      разгон {}%      постоянная скорость {}%",
                num(100. * law.spans().0),
                num(100. * law.coast)
            )
        };
        s.text(
            pos2(88., y),
            Align2::LEFT_CENTER,
            format!("{leg}    {}{k}{fractions}", law.shape.name()),
            16.,
            MUTED,
        );
    }
    s.line(pos2(86., 274.), pos2(874., 274.), Stroke::new(1., LIGHT));
}

fn results(s: &mut Sheet, spec: Spec, sol: &Solution) {
    let l = sol.layout;
    let rocker = matches!(spec.follower, Follower::Rocker { .. });
    let (ax, key, minimum) = if rocker {
        ("Межосевое расстояние", "aw", sol.region.apex.len())
    } else {
        ("Эксцентриситет", "e", -sol.region.apex.x)
    };
    let items = [
        (
            if rocker {
                "Минимальное межосевое расстояние"
            } else {
                "Эксцентриситет в вершине ОДР"
            },
            if rocker { "aw min" } else { "e*" },
            minimum,
            "мм",
        ),
        ("Радиус в вершине ОДР", "r₀min", sol.region.r_min, "мм"),
        (ax, key, l.axis(), "мм"),
        ("Радиус начальной шайбы", "r₀", l.r0, "мм"),
        ("Минимальный радиус кривизны ЦПК", "ρmin", sol.rho, "мм"),
        ("Радиус ролика", "rр", sol.roller, "мм"),
        ("Радиус основной окружности", "R₀", l.r0 - sol.roller, "мм"),
        (
            "Наибольший модуль угла давления",
            "|θ|max",
            sol.peak.1.to_degrees().abs(),
            "°",
        ),
    ];
    let x = [1675., 2100., 2220., 2335., 2480.];
    let top = 75.;
    let bottom = top + 31. * (items.len() + 1) as f32;
    s.text(
        pos2(x[0], 45.),
        Align2::LEFT_CENTER,
        "Результаты расчёта",
        22.,
        INK,
    );
    if let Some(b) = sol.bearing {
        s.text(
            pos2(x[4], 45.),
            Align2::RIGHT_CENTER,
            format!(
                "Подшипник {}     {} × {} × {} мм",
                b.id,
                num(b.bore),
                num(b.diameter),
                num(b.width)
            ),
            17.,
            TEAL,
        );
    }
    for i in 0..=items.len() + 1 {
        let y = top + 31. * i as f32;
        s.line(pos2(x[0], y), pos2(x[4], y), Stroke::new(1., INK));
    }
    for at in x {
        s.line(pos2(at, top), pos2(at, bottom), Stroke::new(1., INK));
    }
    let mut row = |i: usize, fields: [&str; 4], c: Color32| {
        for (j, text) in fields.into_iter().enumerate() {
            let (at, align) = if j == 0 {
                (x[j] + 11., Align2::LEFT_CENTER)
            } else {
                ((x[j] + x[j + 1]) * 0.5, Align2::CENTER_CENTER)
            };
            s.text(pos2(at, top + 15.5 + i as f32 * 31.), align, text, 16., c);
        }
    };
    row(0, ["Параметр", "Обозн.", "Ед. изм.", "Значение"], TEAL);
    for (i, (text, key, value, unit)) in items.into_iter().enumerate() {
        let valid = (i != 5 || sol.roller_found) && (i != 6 || sol.can_draw_contact(spec));
        let n = if valid {
            fmt(value, 3)
        } else {
            "—".to_string()
        };
        row(i + 1, [text, key, unit, &n], INK);
    }
    if let Some(message) = sol.warning(spec) {
        s.text(
            pos2(x[0], bottom + 22.),
            Align2::LEFT_CENTER,
            message,
            14.,
            RED,
        );
    } else {
        s.text(
            pos2(x[0], bottom + 22.),
            Align2::LEFT_CENTER,
            format!(
                "При φ₁ = {}°    |θ|max = {}° ≤ [θ] = {}°",
                num(sol.peak.0.to_degrees()),
                num(sol.peak.1.abs().to_degrees()),
                num(spec.limit)
            ),
            17.,
            TEAL,
        );
    }
}

fn draw(s: &mut Sheet, spec: Spec, sol: &Solution) {
    s.paper = true;
    frame(s, rect(60., 15., 2508., 1767.));
    data(s, spec);
    results(s, spec, sol);
    s.panel(rect(79., 322., 862., 1335.));
    diagrams::plots(s, spec.cycle, None, false);
    s.text(
        pos2(88., 298.),
        Align2::LEFT_CENTER,
        "Аналоги ускорения и скорости, перемещение точки B",
        20.,
        INK,
    );
    s.panel(rect(69., 1380., 910., 1752.));
    diagrams::pressure_plot(s, spec, sol, None, false);
    s.text(
        pos2(88., 1358.),
        Align2::LEFT_CENTER,
        "Угол давления",
        20.,
        INK,
    );
    s.panel(rect(900., 54., 1642., 500.));
    let k = relation::draw(s, spec, sol, None, relation::Domain::Common);
    s.text(
        pos2(911., 37.),
        Align2::LEFT_CENTER,
        "Диаграмма кинематических отношений",
        20.,
        INK,
    );
    s.text(
        pos2(1630., 37.),
        Align2::RIGHT_CENTER,
        format!("μS = μvq = μl = {} мм/м", num(k as f64 * 1000. / 3.)),
        15.,
        MUTED,
    );
    s.panel(rect(897., 501., 2491., 1691.));
    let k = profiles::mechanism(s, spec, sol, 0., true, false);
    s.text(
        pos2(1675., 439.),
        Align2::LEFT_CENTER,
        "Построение профиля методом обращения движения",
        21.,
        INK,
    );
    s.text(
        pos2(1675., 472.),
        Align2::LEFT_CENTER,
        format!("μl = {} мм/м", num(k as f64 * 1000. / 3.)),
        17.,
        MUTED,
    );
    let descriptions = if sol.can_draw_contact(spec) && sol.roller > 0. {
        "ЦПК — центровой профиль       КПК — конструктивный профиль"
    } else {
        "ЦПК — центровой профиль"
    };
    s.text(
        pos2(937., 1732.),
        Align2::LEFT_CENTER,
        descriptions,
        17.,
        MUTED,
    );
    frame(s, rect(1953., 1696., 2508., 1767.));
    for x in [2285., 2415.] {
        s.line(pos2(x, 1696.), pos2(x, 1767.), BORDER);
    }
    s.text(
        pos2(2119., 1732.),
        Align2::CENTER_CENTER,
        "Кулачковый механизм",
        23.,
        INK,
    );
    s.text(
        pos2(2350., 1732.),
        Align2::CENTER_CENTER,
        "Лист 4",
        20.,
        INK,
    );
    s.text(pos2(2462., 1732.), Align2::CENTER_CENTER, "А1", 20., INK);
}

fn svg(ui: &Ui, spec: Spec, sol: &Solution) -> String {
    let mut s = Sheet::new(ui, Rect::from_min_size(Pos2::ZERO, SIZE));
    s.svg=Some(r#"<svg xmlns="http://www.w3.org/2000/svg" xml:space="preserve" width="841mm" height="594mm" viewBox="0 0 2523 1782" font-family="Segoe UI, Arial, sans-serif" stroke-linejoin="round" stroke-linecap="round">
<title>Кулачковый механизм. Лист 4</title>
<rect width="100%" height="100%" fill="white"/>
"#.into());
    draw(&mut s, spec, sol);
    let mut output = s.svg.unwrap();
    output.push_str("</svg>\n");
    output
}

pub(super) fn show(ui: &mut Ui, spec: Spec, sol: &Solution, zoom: &mut f32, notice: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Лист 4   А1").size(18.).strong());
        if ui.button("Вписать").clicked() {
            *zoom = 1.;
        }
        if ui.button("−").clicked() {
            *zoom = (*zoom / 1.5).max(1.);
        }
        if ui.button("+").clicked() {
            *zoom = (*zoom * 1.5).min(8.);
        }
        ui.label(format!("{:.0}%", *zoom * 100.));
        if ui.button("Сохранить SVG…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("cam-sheet.svg")
                .add_filter("Чертёж SVG", &["svg"])
                .save_file()
        {
            *notice = match std::fs::write(&path, svg(ui, spec, sol)) {
                Ok(()) => format!("Чертёж сохранён в {}", path.display()),
                Err(error) => format!("Не удалось сохранить чертёж. {error}"),
            };
        }
    });
    ui.separator();
    let space = ui.available_size();
    let factor = (*zoom * (space.x / SIZE.x).min(space.y / SIZE.y)).max(0.01);
    egui::ScrollArea::both()
        .id_salt("cam_sheet")
        .show(ui, |ui| {
            let size = SIZE * factor;
            let (target, _) = ui.allocate_exact_size(size.max(space), Sense::hover());
            let target = Rect::from_center_size(target.center(), size);
            let transform = TSTransform::new(target.min.to_vec2(), factor);
            let clip = transform
                .inverse()
                .mul_rect(ui.clip_rect().intersect(target));
            let layer = ui.layer_id();
            let start = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
            let mut sheet = Sheet::new(ui, Rect::from_min_size(Pos2::ZERO, SIZE));
            sheet.p = egui::Painter::new(ui.ctx().clone(), layer, clip);
            draw(&mut sheet, spec, sol);
            ui.ctx().graphics_mut(|g| {
                let list = g.entry(layer);
                list.transform_range(start, list.next_idx(), transform);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawing_and_table_export_both_profiles_in_the_same_units_as_the_screen() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let spec = Spec::default();
            let sol = calculate(spec).unwrap();
            let drawing = svg(ui, spec, &sol);
            let table = formulas::csv(spec, &sol);
            for item in [
                "841mm",
                "594mm",
                "ЦПК",
                "КПК",
                "ОДР III",
                "Кулачковый механизм",
                "Подшипник 102",
                "125",
                "60",
                "16",
                "44",
                "2000 мм/м",
                "1000 мм/м",
            ] {
                assert!(drawing.contains(item), "{item}");
            }
            assert!(!drawing.contains("NaN"));
            assert!(!drawing.contains("inf"));
            assert_eq!(table.lines().count(), 722);
            assert!(table.lines().nth(156).unwrap().starts_with("77,5;"));
            assert!(table.lines().all(|l| l.split(';').count() == 9));
            if let Some(dir) = std::env::var_os("DIADA_CAM_OUTPUT") {
                let dir = std::path::Path::new(&dir);
                std::fs::write(dir.join("cam-75V.svg"), drawing).unwrap();
                std::fs::write(dir.join("cam-75V.csv"), table).unwrap();
            }
        });
        output.textures_delta.clear();
    }
}
