use super::*;

const STEPS: usize = 720;

fn table_degrees(index: usize) -> f64 {
    index as f64 * 360. / STEPS as f64
}

fn row(spec: Spec, sol: &Solution, q: f64) -> [String; 9] {
    let m = spec.cycle.at(q);
    let p = sol.layout.profile(q, m);
    let k = p.contact(spec.sign(), sol.roller);
    let mut row = [
        q.to_degrees(),
        m.a / 1000.,
        m.v / 1000.,
        m.s / 1000.,
        sol.layout.pressure(m).to_degrees(),
        p.pitch.x,
        p.pitch.y,
        k.x,
        k.y,
    ]
    .map(|x| fmt(x, 6));
    if !sol.can_draw_contact(spec) {
        row[7].clear();
        row[8].clear();
    }
    row
}

const COLUMNS: [&str; 9] = [
    "φ₁, °",
    "aqB, м",
    "vqB, м",
    "SB, м",
    "θ, °",
    "Px, мм",
    "Py, мм",
    "Kx, мм",
    "Ky, мм",
];

pub(super) fn csv(spec: Spec, sol: &Solution) -> String {
    let mut result = String::from("\u{feff}");
    result.push_str(&COLUMNS.join(";"));
    result.push_str("\r\n");
    for i in 0..=STEPS {
        result.push_str(&row(spec, sol, table_degrees(i).to_radians()).join(";"));
        result.push_str("\r\n");
    }
    result
}

pub(super) fn table(
    ui: &mut Ui,
    spec: Spec,
    sol: &Solution,
    degrees: &mut f64,
    notice: &mut String,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Координаты профилей").size(18.).strong());
        if ui.button("Сохранить CSV…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("cam.csv")
                .add_filter("Таблица", &["csv"])
                .save_file()
        {
            *notice = match std::fs::write(&path, csv(spec, sol)) {
                Ok(()) => format!("Таблица сохранена в {}", path.display()),
                Err(e) => format!("Не удалось сохранить таблицу. {e}"),
            };
        }
    });
    ui.small("Основное вращение, шаг 0,5°. P лежит на центровом профиле, K на конструктивном. Начало координат в O₁.");
    ui.separator();
    egui::ScrollArea::both()
        .id_salt("cam_table")
        .show_rows(ui, 22., STEPS + 2, |ui, range| {
            for i in range {
                let q = table_degrees(i.saturating_sub(1));
                let fields = if i == 0 {
                    COLUMNS.map(str::to_string)
                } else {
                    row(spec, sol, q.to_radians())
                };
                ui.horizontal(|ui| {
                    ui.set_min_height(22.);
                    for (j, text) in fields.into_iter().enumerate() {
                        let w = if j == 0 { 56. } else { 86. };
                        let rect = ui.allocate_space(vec2(w, 22.)).1;
                        if i == 0 {
                            ui.put(
                                rect,
                                egui::Label::new(RichText::new(text).strong().color(TEAL)),
                            );
                        } else if j == 0 {
                            if ui
                                .put(
                                    rect,
                                    egui::Button::selectable((*degrees - q).abs() < 0.25, text),
                                )
                                .clicked()
                            {
                                *degrees = q;
                            }
                        } else {
                            ui.painter().text(
                                rect.right_center(),
                                Align2::RIGHT_CENTER,
                                text,
                                egui::FontId::proportional(14.),
                                INK,
                            );
                        }
                    }
                });
            }
        });
}

fn n(x: f64) -> String {
    fmt(x, 5)
}

fn equation(ui: &mut Ui, expr: &str, substitution: String) {
    ui.add_space(4.);
    ui.label(RichText::new(expr).strong().color(INK).size(16.));
    ui.label(RichText::new(substitution).color(TEAL).size(15.));
}

fn title(ui: &mut Ui, name: &str) {
    ui.add_space(7.);
    ui.separator();
    ui.label(RichText::new(name).color(INK).size(18.).strong());
}

fn law_details(ui: &mut Ui, law: Law, u: f64) {
    if law.shape == Shape::Uniform {
        equation(
            ui,
            "f(u) = u,   f' = 1,   f'' = 0 внутри фазы",
            format!("f({}) = {}. На границах скорость имеет скачок.", n(u), n(u)),
        );
        return;
    }
    let (a, b) = law.spans();
    let k = law.factor();
    let g = law.normalized(u);
    equation(
        ui,
        "A = 1 / (p F₁(1) + c + b F₂(1))",
        format!(
            "A = 1 / ({} × {} + {} + {} × {}) = {}",
            n(a),
            n(law.primitive(1., false).s),
            n(law.coast),
            n(b),
            n(law.primitive(1., true).s),
            n(k)
        ),
    );
    if u >= a && u < 1. - b {
        equation(
            ui,
            "Постоянная скорость. f = A (p F₁(1) + u − p),   f' = A,   f'' = 0",
            format!(
                "f = {} × ({} × {} + {} − {}) = {}",
                n(k),
                n(a),
                n(law.primitive(1., false).s),
                n(u),
                n(a),
                n(g.s)
            ),
        );
        return;
    }
    let braking = u >= 1. - b - 1e-13;
    let length = if braking { b } else { a };
    let t = if braking { (1. - u) / b } else { u / a };
    if braking {
        ui.label(format!(
            "Торможение. t = (1 − u) / b = (1 − {}) / {} = {}",
            n(u),
            n(b),
            n(t)
        ));
    } else {
        ui.label(format!(
            "Разгон. t = u / p = {} / {} = {}",
            n(u),
            n(a),
            n(t)
        ));
    }
    let f = law.primitive(t, braking);
    let functions = match law.shape {
        Shape::Trapezoid => {
            let (h, j) = if braking {
                (law.ratio, 1.)
            } else {
                (1., law.ratio)
            };
            ui.label(format!(
                "Начальная и конечная ординаты участка от неподвижного конца. H = {}, J = {}.",
                n(h),
                n(j)
            ));
            "F = t² (H + (J − H)t / 3) / (H + J),   F' = t (2H + (J − H)t) / (H + J),   F'' = 2 (H + (J − H)t) / (H + J)"
        }
        Shape::Rectangle => "F = t² / 2,   F' = t,   F'' = 1",
        Shape::Linear => "F = t² (1 − t/3),   F' = t (2 − t),   F'' = 2 (1 − t)",
        Shape::Cosine => "F = 2 (1 − cos(πt/2)) / π,   F' = sin(πt/2),   F'' = π cos(πt/2) / 2",
        Shape::Triangle if t < 0.5 => "F = 2t³ / 3,   F' = 2t²,   F'' = 4t",
        Shape::Triangle => "F = t − 0,5 + 2(1 − t)³ / 3,   F' = 1 − 2(1 − t)²,   F'' = 4(1 − t)",
        Shape::Sine => "F = (t − sin(πt)/π) / 2,   F' = (1 − cos(πt)) / 2,   F'' = π sin(πt) / 2",
        Shape::Harmonic => {
            "F = t²/2 + (cos(2πt) − 1) / (4π²),   F' = t − sin(2πt)/(2π),   F'' = 1 − cos(2πt)"
        }
        Shape::Uniform => unreachable!(),
    };
    equation(
        ui,
        functions,
        format!(
            "F({0}) = {1},   F'({0}) = {2},   F''({0}) = {3}",
            n(t),
            n(f.s),
            n(f.v),
            n(f.a)
        ),
    );
    let (prefix, sign, expr) = if braking {
        (
            "1 − ",
            "−",
            "f = 1 − A b F,   f' = A F',   f'' = −A F'' / b",
        )
    } else {
        ("", "", "f = A p F,   f' = A F',   f'' = A F'' / p")
    };
    equation(
        ui,
        expr,
        format!(
            "f = {prefix}{} × {} × {} = {}\nf' = {} × {} = {}     f'' = {sign}{} × {} / {} = {}",
            n(k),
            n(length),
            n(f.s),
            n(g.s),
            n(k),
            n(f.v),
            n(g.v),
            n(k),
            n(f.a),
            n(length),
            n(g.a)
        ),
    );
}

fn trapezoid(ui: &mut Ui, law: Law, u: f64, span: f64, h: f64, m: Motion) {
    let d = span.abs();
    let k = law.ratio;
    let end = (1. + k) / 8.;
    let a = h / (d * d * end);
    let r = law.normalized(u);
    let (ga, gv, gs) = (r.a * end, r.v * end, r.s * end);
    let (first, second, sign) = if span < 0. {
        ("aq₃", "aq₄", "−")
    } else {
        ("aq₁", "aq₂", "")
    };
    let ratio = if (k - 4. / 3.).abs() < 1e-10 {
        "4/3".to_owned()
    } else {
        n(k)
    };
    equation(
        ui,
        "gs(1) = (1 + k) / 8",
        format!("gs(1) = (1 + {ratio}) / 8 = {}", n(end)),
    );
    equation(
        ui,
        &format!("{first} = hB / (Δφ² gs(1)),   {second} = k {first}"),
        format!(
            "{first} = {} / ({}² × {}) = {} м\n{second} = {ratio} × {} = {} м",
            n(h),
            n(d),
            n(end),
            fmt(a, 7),
            fmt(a, 7),
            fmt(a * k, 7)
        ),
    );
    let braking = u >= 0.5 - 1e-13;
    let t = if braking { u - 0.5 } else { u };
    let v1 = t + (k - 1.) * t * t;
    let s1 = t * t / 2. + (k - 1.) * t.powi(3) / 3.;
    let minus = if braking { "−" } else { "" };
    ui.label(if braking {
        "Вторая половина фазы. t = u − 0,5."
    } else {
        "Первая половина фазы. t = u."
    });
    equation(
        ui,
        &format!("ga = {minus}[1 + 2(k − 1)t]"),
        format!("ga = {minus}[1 + 2 × ({ratio} − 1) × {}] = {}", n(t), n(ga)),
    );
    equation(
        ui,
        "gv₁(t) = t + (k − 1)t²,   gs₁(t) = t²/2 + (k − 1)t³/3",
        format!(
            "gv₁ = {0} + ({ratio} − 1) × {0}² = {1}\ngs₁ = {0}²/2 + ({ratio} − 1) × {0}³/3 = {2}",
            n(t),
            n(v1),
            n(s1)
        ),
    );
    if braking {
        let half_v = (k + 1.) / 4.;
        let half_s = (k + 2.) / 24.;
        equation(
            ui,
            "gv = gv₁(0,5) − gv₁(t),   gs = gs₁(0,5) + gv₁(0,5)t − gs₁(t)",
            format!(
                "gv = {0} − {1} = {2}\ngs = {3} + {0} × {4} − {5} = {6}",
                n(half_v),
                n(v1),
                n(gv),
                n(half_s),
                n(t),
                n(s1),
                n(gs)
            ),
        );
    } else {
        ui.label("gv = gv₁(t),   gs = gs₁(t)");
    }
    equation(
        ui,
        &format!("aqB = {first} ga,   vqB = {sign}{first} Δφ gv,   SB = {first} Δφ² gs"),
        format!(
            "aqB = {0} × ({1}) = {2} м\nvqB = {sign}{0} × {3} × {4} = {5} м\nSB = {0} × {3}² × {6} = {7} м",
            fmt(a, 7),
            n(ga),
            fmt(m.a / 1000., 7),
            n(d),
            n(gv),
            fmt(m.v / 1000., 7),
            n(gs),
            fmt(m.s / 1000., 7)
        ),
    );
}

fn rectangular_law(ui: &mut Ui, c: Cycle, law: Law, returning: bool) {
    let (phase, k, first, second, span) = if returning {
        ("φс", "k₂", "aq₄", "aq₃", c.fall)
    } else {
        ("φу", "k₁", "aq₁", "aq₂", c.rise)
    };
    let ratio = (1. - law.split) / law.split;
    let (p, b) = law.spans();
    let duration = span.to_radians();
    let h = c.lift / 1000.;
    let peak = 2. * h / (duration * (1. + law.coast));
    let cut = p * span;
    equation(
        ui,
        &format!("{k} = {first} / {second},   {phase}* = {phase} (1 − c) / (1 + {k})"),
        format!(
            "{phase}* = {}° × (1 − {}) / (1 + {}) = {}°",
            num(span),
            n(law.coast),
            n(ratio),
            n(cut)
        ),
    );
    if returning {
        equation(
            ui,
            "φ₁* = φр − φс*",
            format!(
                "φ₁* = {}° − {}° = {}°",
                num(c.work().to_degrees()),
                n(cut),
                n(c.work().to_degrees() - cut)
            ),
        );
    }
    equation(
        ui,
        &format!("|vqmax| = 2 hB / ({phase} (1 + c))"),
        format!(
            "|vqmax| = 2 × {} / ({} × (1 + {})) = {} м",
            n(h),
            n(duration),
            n(law.coast),
            n(peak)
        ),
    );
    equation(
        ui,
        &format!("{first} = |vqmax| / {phase}*,   {second} = {first} / {k}"),
        format!(
            "{first} = {} / {} = {} м     {second} = {} / {} = {} м",
            n(peak),
            n(p * duration),
            n(peak / (p * duration)),
            n(peak / (p * duration)),
            n(ratio),
            n(peak / (b * duration))
        ),
    );
}

fn kinematics(ui: &mut Ui, c: Cycle, q: f64) {
    let m = c.at(q);
    title(ui, "I. Кинематические диаграммы");
    equation(
        ui,
        "φр = φу + φдв + φс,   φбв = 2π − φр",
        format!(
            "φр = ({} + {} + {}) × π / 180 = {} рад     φбв = {}°",
            num(c.rise),
            num(c.dwell),
            num(c.fall),
            n(c.work()),
            num(360. - c.work().to_degrees())
        ),
    );
    equation(
        ui,
        "ω₁ = 2πn / 60",
        format!("ω₁ = 2π × {} / 60 = {} рад/с", num(c.rpm), n(c.omega())),
    );
    ui.label("vqB = ∫ aqB dφ₁,   SB = ∫ vqB dφ₁. Углы в формулах подставляются в радианах.");
    if let Some((law, u, span)) = c.leg(q) {
        let g = law.normalized(u);
        let d = span.abs();
        let h = c.lift / 1000.;
        let sign = if span < 0. { "−" } else { "" };
        ui.label(format!(
            "{} закон. hB = {} м,   Δφ = {}° × π / 180 = {} рад",
            law.shape.name(),
            n(h),
            num(d.to_degrees()),
            n(d)
        ));
        if span < 0. {
            equation(
                ui,
                "u = (φр − φ₁) / φс",
                format!("u = ({} − {}) / {} = {}", n(c.work()), n(q), n(d), n(u)),
            );
        } else {
            equation(
                ui,
                "u = φ₁ / φу",
                format!("u = {} / {} = {}", n(q), n(d), n(u)),
            );
        }
        if law.shape == Shape::Rectangle {
            ui.label(
                "c — доля фазы с постоянной скоростью. Ускорения в отношении k берутся по модулю.",
            );
            rectangular_law(ui, c, law, span < 0.);
        }
        if law.shape == Shape::Trapezoid && law.split == 0.5 && law.coast == 0. {
            trapezoid(ui, law, u, span, h, m);
        } else {
            if law.shape != Shape::Uniform {
                ui.label("В долях фазы p отвечает за разгон, c за равномерный ход, b за торможение. На сближении отсчёт u обратный.");
            }
            law_details(ui, law, u);
            equation(
                ui,
                "aqB = hB f''(u) / Δφ²",
                format!(
                    "aqB = {} × {} / {}² = {} м",
                    n(h),
                    n(g.a),
                    n(d),
                    fmt(m.a / 1000., 7)
                ),
            );
            equation(
                ui,
                "vqB = ± hB f'(u) / Δφ",
                format!(
                    "vqB = {sign}{} × {} / {} = {} м",
                    n(h),
                    n(g.v),
                    n(d),
                    fmt(m.v / 1000., 7)
                ),
            );
            equation(
                ui,
                "SB = hB f(u)",
                format!("SB = {} × {} = {} м", n(h), n(g.s), fmt(m.s / 1000., 7)),
            );
        }
    } else {
        ui.label(format!(
            "Выстой. SB = {} м,   vqB = aqB = 0.",
            n(m.s / 1000.)
        ));
    }
    equation(
        ui,
        "vB = vqB ω₁,   aBτ = aqB ω₁²",
        format!(
            "vB = {} × {} = {} м/с\naBτ = {} × {}² = {} м/с²",
            fmt(m.v / 1000., 7),
            n(c.omega()),
            n(m.v * c.omega() / 1000.),
            fmt(m.a / 1000., 7),
            n(c.omega()),
            n(m.a * c.omega().powi(2) / 1000.)
        ),
    );
}

fn vertex(ui: &mut Ui, region: &synthesis::Region) {
    let [a, b] = region.borders;
    let x = region.apex.x;
    let y = region.apex.y;
    if a.normal.y.abs() < 1e-8 || b.normal.y.abs() < 1e-8 {
        ui.label(format!(
            "Пересечение граничных прямых O₁min = ({}, {}) мм.",
            n(x),
            n(y)
        ));
        return;
    }
    let [[k1, b1], [k2, b2]] = [a, b].map(|line| {
        [
            -line.normal.x / line.normal.y,
            line.normal.dot(line.d) / line.normal.y,
        ]
    });
    equation(
        ui,
        "y = kx + b,   k = −nx / ny,   b = yD − k xD",
        format!(
            "y₁ = {} x + ({})\ny₂ = {} x + ({})",
            n(k1),
            n(b1),
            n(k2),
            n(b2)
        ),
    );
    equation(
        ui,
        "O₁min.   x = (b₂ − b₁) / (k₁ − k₂),   y = k₁ x + b₁",
        format!(
            "x = ({} − ({})) / ({} − ({})) = {} мм\ny = {} × ({}) + ({}) = {} мм",
            n(b2),
            n(b1),
            n(k1),
            n(k2),
            n(x),
            n(k1),
            n(x),
            n(b1),
            n(y)
        ),
    );
}

fn radius_limit(ui: &mut Ui, sol: &Solution) {
    let Some(line) = sol.limiting_line else {
        return;
    };
    let axis = sol.layout.axis();
    let normal = line.normal;
    let h = normal.dot(line.d);
    ui.label(format!(
        "Граница ОДР для выбранного положения оси задана прямой при φ₁ = {}°.",
        n(line.q.to_degrees())
    ));
    equation(
        ui,
        "nx xс + ny yс = H,   H = nx xD + ny yD",
        format!(
            "H = {} × ({}) + ({}) × ({}) = {} мм",
            n(normal.x),
            n(line.d.x),
            n(normal.y),
            n(line.d.y),
            n(h)
        ),
    );
    match sol.layout.follower {
        Follower::Rocker { arm } => {
            let x = (axis * axis + arm * arm - sol.r_limit.powi(2)) / (2. * arm);
            let phi = (x / axis).clamp(-1., 1.).acos();
            equation(
                ui,
                "O₁ = (aw cos φ, −aw sin φ),   α = угол нормали к прямой",
                format!(
                    "cos(φ + α) = H / aw = {} / {} = {}\nφ = arccos({}) − ({}) = {} рад",
                    n(h),
                    num(axis),
                    n(h / axis),
                    n(h / axis),
                    n(line.angle),
                    n(phi)
                ),
            );
            equation(
                ui,
                "rпред = √(aw² + lт² − 2 aw lт cos φ)",
                format!(
                    "rпред = √({0}² + {1}² − 2 × {0} × {1} × cos {2}) = {3} мм",
                    num(axis),
                    num(arm),
                    n(phi),
                    n(sol.r_limit)
                ),
            );
        }
        Follower::Translating { .. } => {
            let s = (-normal.x * axis - h) / normal.y;
            equation(
                ui,
                "S₀min = (−nx e − H) / ny,   rпред = √(e² + S₀min²)",
                format!(
                    "S₀min = (−({}) × ({}) − ({})) / {} = {} мм\nrпред = √(({})² + {}²) = {} мм",
                    n(normal.x),
                    n(axis),
                    n(h),
                    n(normal.y),
                    n(s),
                    n(axis),
                    n(s),
                    n(sol.r_limit)
                ),
            );
        }
    }
}

fn dimensions(ui: &mut Ui, spec: Spec, sol: &Solution, q: f64) {
    title(ui, "II. Положение оси кулачка и основные размеры");
    let l = sol.layout;
    let c = spec.cycle;
    let region = &sol.region;
    let f = spec.follower;
    let m = c.at(q);
    let d = f.d(m, spec.sign());
    let a = region.apex;
    let axis = l.axis();
    let sign = if spec.clockwise { "−1" } else { "1" };
    let kind = if spec.reversible {
        "на удалении и сближении"
    } else {
        "только на удалении"
    };
    ui.label(format!(
        "Длины далее в мм. Знак вращения σ = {sign}. Ограничение [θ] = {}° действует {kind}.",
        num(spec.limit)
    ));
    match f {
        Follower::Rocker { arm } => {
            let psi = m.s / arm;
            equation(
                ui,
                "ψ = SB / lт,   D = (lт − σ vqB) (cos ψ, sin ψ)",
                format!(
                    "ψ = {} / {} = {} рад\nD = ({} − ({sign}) × ({})) × (cos {}, sin {}) = ({}, {})",
                    n(m.s),
                    num(arm),
                    n(psi),
                    num(arm),
                    n(m.v),
                    n(psi),
                    n(psi),
                    n(d.x),
                    n(d.y)
                ),
            );
        }
        Follower::Translating { .. } => {
            equation(
                ui,
                "D = (−σ vqB, SB)",
                format!(
                    "D = (−({sign}) × ({}), {}) = ({}, {})",
                    n(m.v),
                    n(m.s),
                    n(d.x),
                    n(d.y)
                ),
            );
        }
    }
    ui.label("Через D проходят границы под углом [θ] к вектору скорости B. Их общая допустимая область определяет положение O₁.");
    let [p, b] = region.borders;
    for (i, line) in [p, b].into_iter().enumerate() {
        let v = line.normal;
        equation(
            ui,
            "nx (x − xD) + ny (y − yD) ≤ 0",
            format!(
                "D{} при φ₁ = {}°     {} × (x − ({})) + ({}) × (y − ({})) ≤ 0",
                i + 1,
                num(line.q.to_degrees()),
                n(v.x),
                n(line.d.x),
                n(v.y),
                n(line.d.y)
            ),
        );
    }
    vertex(ui, region);
    match f {
        Follower::Rocker { arm } => {
            equation(
                ui,
                "aw min = √(x² + y²),   r₀min = √((x − lт)² + y²)",
                format!(
                    "aw min = √({}² + ({})²) = {} мм\nr₀min = √(({} − {})² + ({})²) = {} мм",
                    n(a.x),
                    n(a.y),
                    n(a.len()),
                    n(a.x),
                    num(arm),
                    n(a.y),
                    n(region.r_min)
                ),
            );
            equation(
                ui,
                "xс = (aw² + lт² − r₀²) / (2lт),   yс = −√(aw² − xс²)",
                format!(
                    "xс = ({}² + {}² − {}²) / (2 × {}) = {} мм\nyс = −√({}² − {}²) = {} мм",
                    num(axis),
                    num(arm),
                    num(l.r0),
                    num(arm),
                    n(l.center.x),
                    num(axis),
                    n(l.center.x),
                    n(l.center.y)
                ),
            );
            equation(
                ui,
                "φ₂₀ = arccos(xс / aw),   γ = φ₂₀ + SB / lт",
                format!(
                    "φ₂₀ = arccos({} / {}) = {} рад\nγ = {} + {} / {} = {} рад",
                    n(l.center.x),
                    num(axis),
                    n(l.initial_angle()),
                    n(l.initial_angle()),
                    n(m.s),
                    num(arm),
                    n(l.initial_angle() + m.s / arm)
                ),
            );
        }
        Follower::Translating { .. } => {
            equation(
                ui,
                "r₀min = √(x² + y²),   S₀ = √(r₀² − e²)",
                format!(
                    "r₀min = √(({})² + ({})²) = {} мм\nS₀ = √({}² − ({})²) = {} мм",
                    n(a.x),
                    n(a.y),
                    n(region.r_min),
                    num(l.r0),
                    num(axis),
                    n(-l.center.y)
                ),
            );
        }
    }
    if sol.r_limit.is_finite() {
        radius_limit(ui, sol);
        let method = if spec.manual.is_some() {
            "Введено вручную"
        } else {
            "По ряду Ra40"
        };
        ui.label(format!(
            "После пересчёта по границе ОДР rпред = {} мм. {method} r₀ = {} мм.",
            n(sol.r_limit),
            num(l.r0)
        ));
        if (sol.first_radius - l.r0).abs() > 1e-8 {
            ui.label(format!(
                "Для r₀ = {} мм ролик не прошёл проверку кривизны. Подбор продолжен до r₀ = {} мм.",
                num(sol.first_radius),
                num(l.r0)
            ));
        }
    }
    title(ui, "Угол давления");
    let pressure = l.pressure(m);
    let (expr, values) = match f {
        Follower::Rocker { arm } => {
            let gamma = l.initial_angle() + m.s / arm;
            (
                "θ = arctg((vqB + σ (aw cos γ − lт)) / (aw sin γ))",
                format!(
                    "({} + ({sign}) × ({} cos {} − {})) / ({} sin {})",
                    n(m.v),
                    num(axis),
                    n(gamma),
                    num(arm),
                    num(axis),
                    n(gamma)
                ),
            )
        }
        Follower::Translating { .. } => (
            "θ = arctg((vqB − σ e) / (S₀ + SB))",
            format!(
                "({} − ({sign}) × ({})) / ({} + {})",
                n(m.v),
                num(axis),
                n(-l.center.y),
                n(m.s)
            ),
        ),
    };
    equation(
        ui,
        expr,
        format!(
            "θ = arctg({values}) = {} рад = {}°",
            n(pressure),
            num(pressure.to_degrees())
        ),
    );
    let max = sol.peak.1.to_degrees().abs();
    ui.label(format!(
        "При φ₁ = {}° максимум |θ| = {}° {} [θ] = {}°.",
        num(sol.peak.0.to_degrees()),
        num(max),
        if max <= spec.limit + 1e-6 { "≤" } else { ">" },
        num(spec.limit)
    ));
}

fn derivatives(ui: &mut Ui, sol: &Solution) {
    let l = sol.layout;
    let (a, m) = sol.critical;
    let curve = l.profile(a, m);
    let alpha = l.sign * a;
    let t = curve.tangent.rotate(alpha);
    let z = curve.second.rotate(alpha);
    let sign = if l.sign < 0. { "−1" } else { "1" };
    let v = n(m.v);
    let g = n(m.a);
    ui.label(format!(
        "В этом положении vqB = {v} мм, g = aqB = {g} мм. Производные берутся по углу в радианах."
    ));
    match l.follower {
        Follower::Rocker { arm } => {
            let gamma = l.initial_angle() + m.s / arm;
            let angle = n(gamma);
            let h = n((arm - l.sign * m.v).powi(2) / arm);
            let arm = num(arm);
            let axis = num(l.axis());
            equation(
                ui,
                "U = (σ lт − vqB) sin γ,   Ty = (vqB − σ lт) cos γ + σ aw",
                format!(
                    "U = (({sign}) × {arm} − ({v})) sin {angle} = {} мм\nTy = (({v}) − ({sign}) × {arm}) cos {angle} + ({sign}) × {axis} = {} мм",
                    n(t.x),
                    n(t.y)
                ),
            );
            equation(
                ui,
                "H = (lт − σ vqB)² / lт,   E = −g sin γ − H cos γ + aw,   Z = g cos γ − H sin γ",
                format!(
                    "H = ({arm} − ({sign}) × ({v}))² / {arm} = {h} мм\nE = −({g}) sin {angle} − {h} cos {angle} + {axis} = {} мм\nZ = ({g}) cos {angle} − {h} sin {angle} = {} мм",
                    n(z.x),
                    n(z.y)
                ),
            );
        }
        Follower::Translating { .. } => {
            let y = n(l.position(m.s).y);
            let e = n(l.axis());
            equation(
                ui,
                "U = σ yB,   Ty = vqB − σ e,   E = 2 σ vqB − e,   Z = g − yB",
                format!(
                    "U = ({sign}) × {y} = {} мм     Ty = ({v}) − ({sign}) × ({e}) = {} мм\nE = 2 × ({sign}) × ({v}) − ({e}) = {} мм     Z = ({g}) − {y} = {} мм",
                    n(t.x),
                    n(t.y),
                    n(z.x),
                    n(z.y)
                ),
            );
        }
    }
    equation(
        ui,
        "P' = Rot(−σ φ₁) (U, Ty),   P'' = Rot(−σ φ₁) (E, Z)",
        format!(
            "P' = Rot({0}) ({1}, {2}) = ({3}, {4}) мм\nP'' = Rot({0}) ({5}, {6}) = ({7}, {8}) мм",
            n(-alpha),
            n(t.x),
            n(t.y),
            n(curve.tangent.x),
            n(curve.tangent.y),
            n(z.x),
            n(z.y),
            n(curve.second.x),
            n(curve.second.y)
        ),
    );
}

fn profiles(ui: &mut Ui, spec: Spec, sol: &Solution, q: f64) {
    let l = sol.layout;
    let c = spec.cycle;
    let (a, m) = sol.critical;
    let critical = l.profile(a, m);
    let tangent = critical.tangent;
    let second = critical.second;
    let sign = if spec.clockwise { "−1" } else { "1" };
    let r = l.r0;
    title(ui, "Радиус кривизны и ролик");
    if c.hard_impact() {
        ui.colored_label(
            RED,
            "На изломах касательная разрывна. Приведены только значения на гладких участках.",
        );
    }
    ui.label(format!("Наибольшая положительная кривизна ЦПК при φ₁ = {}°. В точках скачка aqB проверяются оба предела.",num(a.to_degrees())));
    derivatives(ui, sol);
    equation(
        ui,
        "κ = σ (P'y P''x − P'x P''y) / (P'x² + P'y²)^(3/2)",
        format!(
            "κmax = ({sign}) × (({}) × ({}) − ({}) × ({})) / ({}² + ({})²)^(3/2) = {} 1/мм",
            n(tangent.y),
            n(second.x),
            n(tangent.x),
            n(second.y),
            n(tangent.x),
            n(tangent.y),
            fmt(1. / sol.rho, 7)
        ),
    );
    equation(
        ui,
        "ρmin = 1 / κmax",
        format!("ρmin = 1 / {} = {} мм", fmt(1. / sol.rho, 7), n(sol.rho)),
    );
    if spec.roller != Roller::Point {
        equation(
            ui,
            "0,25 r₀ ≤ rр ≤ 0,4 r₀,   rр < 0,7 ρmin",
            format!(
                "0,25 × {} = {} мм     0,4 × {} = {} мм     0,7 × {} = {} мм",
                num(r),
                num(0.25 * r),
                num(r),
                num(0.4 * r),
                num(sol.rho),
                num(0.7 * sol.rho)
            ),
        );
        if !sol.roller_found {
            ui.colored_label(
                RED,
                "Ролик в указанных пределах не найден. КПК не построен.",
            );
        } else if let Some(b) = sol.bearing {
            ui.label(format!(
                "Подшипник {} по ГОСТ 8338-2022, таблица 5. d = {} мм, D = {} мм, B = {} мм.",
                b.id,
                num(b.bore),
                num(b.diameter),
                num(b.width)
            ));
            equation(
                ui,
                "rр = D / 2",
                format!("rр = {} / 2 = {} мм", num(b.diameter), num(sol.roller)),
            );
        } else {
            let rule = match spec.roller {
                Roller::Manual(_) => "Задан вручную",
                Roller::Bearing => "Нет подходящего подшипника в выборке. Подбор по Ra40",
                _ => "Подбор по Ra40",
            };
            ui.label(format!("{rule}. rр = {} мм.", num(sol.roller)));
        }
    }
    title(ui, "III. Обращение движения");
    let m = c.at(q);
    let pos = l.position(m.s);
    let curve = l.profile(q, m);
    let phi = spec.sign() * q;
    let d = curve.tangent;
    let k = curve.contact(l.sign, sol.roller);
    match spec.follower {
        Follower::Rocker { arm } => {
            let gamma = l.initial_angle() + m.s / arm;
            equation(
                ui,
                "xB = lт cos γ − aw,   yB = lт sin γ",
                format!(
                    "xB = {} cos {} − {} = {} мм     yB = {} sin {} = {} мм",
                    num(arm),
                    n(gamma),
                    num(l.axis()),
                    n(pos.x),
                    num(arm),
                    n(gamma),
                    n(pos.y)
                ),
            );
        }
        Follower::Translating { .. } => {
            equation(
                ui,
                "xB = e,   yB = S₀ + SB",
                format!(
                    "xB = {} мм     yB = {} + {} = {} мм",
                    num(l.axis()),
                    n(-l.center.y),
                    n(m.s),
                    n(pos.y)
                ),
            );
        }
    }
    equation(
        ui,
        "ЦПК.  α = σ φ₁,   Px = xB cos α + yB sin α,   Py = yB cos α − xB sin α",
        format!(
            "Px = ({}) cos({}) + ({}) sin({}) = {} мм\nPy = ({}) cos({}) − ({}) sin({}) = {} мм",
            n(pos.x),
            n(phi),
            n(pos.y),
            n(phi),
            n(curve.pitch.x),
            n(pos.y),
            n(phi),
            n(pos.x),
            n(phi),
            n(curve.pitch.y)
        ),
    );
    if sol.can_draw_contact(spec) {
        equation(
            ui,
            "Lq = √(P'x² + P'y²)",
            format!("Lq = √(({})² + ({})²) = {} мм", n(d.x), n(d.y), n(d.len())),
        );
        equation(
            ui,
            "КПК.  Kx = Px + σ rр P'y / Lq,   Ky = Py − σ rр P'x / Lq",
            format!(
                "Kx = {} + ({sign}) × {} × ({}) / {} = {} мм\nKy = {} − ({sign}) × {} × ({}) / {} = {} мм",
                n(curve.pitch.x),
                num(sol.roller),
                n(d.y),
                n(d.len()),
                n(k.x),
                n(curve.pitch.y),
                num(sol.roller),
                n(d.x),
                n(d.len()),
                n(k.y)
            ),
        );
        equation(
            ui,
            "Ближний выстой.  R₀ = r₀ − rр",
            format!(
                "R₀ = {} − {} = {} мм",
                num(r),
                num(sol.roller),
                num(r - sol.roller)
            ),
        );
    }
}

pub(super) fn show(ui: &mut Ui, spec: Spec, sol: &Solution, q: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Расчёт с подстановкой").size(19.).strong());
        ui.separator();
        ui.colored_label(
            TEAL,
            format!(
                "Основное вращение     {}     φ₁ = {}° = {} рад",
                spec.cycle.phase(q).name(),
                num(q.to_degrees()),
                n(q)
            ),
        );
    });
    egui::ScrollArea::vertical()
        .id_salt("cam_equations")
        .show(ui, |ui| {
            kinematics(ui, spec.cycle, q);
            dimensions(ui, spec, sol, q);
            profiles(ui, spec, sol, q);
            ui.add_space(12.);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_uses_the_same_phase_boundary_as_the_visible_row() {
        let mut spec = condition::spec_75v();
        spec.cycle.rise = 96.;
        spec.cycle.fall = 96.;
        let sol = calculate(spec).unwrap();
        let data = csv(spec, &sol);
        let at_end = data.lines().nth(385).unwrap();
        assert_eq!(at_end, row(spec, &sol, 192_f64.to_radians()).join(";"));
        assert!(at_end.starts_with("192;0;0;0;"));
        let mut impact = spec;
        impact.cycle.up.shape = Shape::Uniform;
        let sol = calculate(impact).unwrap();
        assert!(csv(impact, &sol).lines().skip(1).all(|r| r.ends_with(";;")));
    }
}
