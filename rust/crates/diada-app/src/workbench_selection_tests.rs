//! Clearing a visual selection must never accept or rewrite mechanism data.
use super::*;

const SCENE: &[u8] = include_bytes!("../../../../tests/fixtures/diada-v320-derived/SCENE.DI");

fn loaded(context: &egui::Context) -> Workbench {
    let mut app = Workbench::new(&eframe::CreationContext::_new_kittest(context.clone()));
    app.reset();
    let document = EditableDialogue::open(SCENE, "SELECTION", &TpNumbers).unwrap();
    app.fields = InputFields::for_model(&document.loaded().mechanism);
    app.document = Some(document);
    app
}

fn paint(
    context: &egui::Context,
    app: &mut Workbench,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    paint_at_size(context, app, events, egui::vec2(1320., 840.))
}
fn paint_at_size(
    context: &egui::Context,
    app: &mut Workbench,
    events: Vec<egui::Event>,
    size: egui::Vec2,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let mut output = context.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
    output.textures_delta.clear();
    output
}

fn click(context: &egui::Context, app: &mut Workbench, point: egui::Pos2) -> egui::FullOutput {
    for pressed in [true, false] {
        paint(
            context,
            app,
            vec![
                egui::Event::PointerMoved(point),
                egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    paint(context, app, vec![]);
    paint(context, app, vec![])
}

fn escape(context: &egui::Context, app: &mut Workbench) {
    press_key(context, app, egui::Key::Escape);
}

fn press_key(context: &egui::Context, app: &mut Workbench, key: egui::Key) {
    for pressed in [true, false] {
        paint(
            context,
            app,
            vec![egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    paint(context, app, vec![]);
}

fn type_answer(context: &egui::Context, app: &mut Workbench, answer: &str) {
    let control = egui::Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    };
    paint(
        context,
        app,
        vec![
            egui::Event::ModifiersChanged(control),
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: Some(egui::Key::A),
                pressed: true,
                repeat: false,
                modifiers: control,
            },
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: Some(egui::Key::A),
                pressed: false,
                repeat: false,
                modifiers: control,
            },
        ],
    );
    paint(
        context,
        app,
        vec![
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            egui::Event::Text(answer.into()),
        ],
    );
    paint(context, app, vec![]);
    assert_eq!(app.answer, answer);
}

fn text_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    let positions: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|paint| match &paint.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        positions.len(),
        1,
        "One actual table row must display {label:?}"
    );
    positions[0]
}

fn hinges(output: &egui::FullOutput) -> Vec<egui::Pos2> {
    let positions: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|paint| match &paint.shape {
            egui::Shape::Circle(circle)
                if (circle.radius - 4.5).abs() < 0.001
                    && paint.clip_rect.contains(circle.center) =>
            {
                Some(circle.center)
            }
            _ => None,
        })
        .collect();
    assert!(positions.len() >= 3, "The actual mechanism must be painted");
    positions
}

#[test]
fn rotation_arrow_ends_on_the_tangent() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.open_sketch();
    for view in ["sketch-slider", "sketch-drive", "sketch-drive-cw"] {
        app.sketch.as_mut().unwrap().capture(view);
        paint(&ctx, &mut app, vec![]);
        let frame = paint(&ctx, &mut app, vec![]);
        let center = text_center(&frame, "Ведущее звено") - egui::vec2(0., 36.);
        let mut paths = frame.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Path(path) if path.points.iter().all(|p| p.distance(center) < 34.) => {
                Some(path.points.as_slice())
            }
            _ => None,
        });
        let arc = paths.find(|path| path.len() > 12).unwrap();
        let triangle = paths.find(|path| path.len() == 3).unwrap();
        let base = triangle[1].lerp(triangle[2], 0.5);
        let end = arc[arc.len() - 1];
        assert!(base.distance(end) < 0.1, "disconnected arrowhead in {view}");
        let tangent = (end - arc[arc.len() - 2]).normalized();
        assert!(
            tangent.dot((triangle[0] - base).normalized()) > 0.997,
            "kinked arrow in {view}"
        );
    }
}

#[test]
fn ribbon_and_actions_fit_and_selection_changes_the_illustration() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.open_sketch();
    let tools = [
        "Выбор",
        "Звено",
        "Опора",
        "Ползун",
        "Кулиса",
        "Угол",
        "Ведущее звено",
        "Точка",
        "Сила",
    ];
    for size in [
        egui::vec2(1320., 840.),
        egui::vec2(840., 560.),
        egui::vec2(1160., 740.),
    ] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for (i, view) in [
            "sketch-slider",
            "sketch-link",
            "sketch-ground",
            "sketch-aim",
            "sketch-slot",
            "sketch-angle",
            "sketch-drive",
            "sketch-point",
            "sketch-force",
        ]
        .into_iter()
        .enumerate()
        {
            app.sketch.as_mut().unwrap().capture(view);
            paint_at_size(&ctx, &mut app, vec![], size);
            let frame = paint_at_size(&ctx, &mut app, vec![], size);
            let mut last = 0.;
            for (j, text) in tools.iter().enumerate() {
                let center = frame
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.pos.y < 120. && t.galley.text() == *text => {
                            Some(t.pos + t.galley.size() * 0.5)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing ribbon command {text}"));
                assert!(
                    screen.contains(center) && center.x > last,
                    "{text} {center:?}"
                );
                last = center.x;
                let selected=frame.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(r) if r.rect.contains(center) && r.fill==egui::Color32::from_rgb(0,112,121)));
                assert_eq!(selected, i == j, "{text} {view}");
            }
            for label in ["Рассчитать", "Применить", "Отмена"] {
                assert!(
                    screen.contains(text_center(&frame, label)),
                    "{label} {view}"
                );
            }
            if view == "sketch-aim" {
                let panel_left = text_center(&frame, "Данные").x - 30.;
                let mut last = 0.;
                for label in ["Угол от X", "0°", "90°", "Развернуть", "Задать"]
                {
                    let at = text_center(&frame, label);
                    assert!(
                        at.x > last && at.x < panel_left && at.y < 155.,
                        "{size:?} {label} {at:?}"
                    );
                    last = at.x;
                }
            }
        }
    }
}

#[test]
fn slider_examples_keep_their_labels_separate_at_two_window_sizes() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    for file in [
        "slider-horizontal.diada",
        "slider-down.diada",
        "slider-offset.diada",
    ] {
        app.sketch = Some(crate::sketch::Editor::open_example(file));
        for size in [egui::vec2(840., 560.), egui::vec2(1120., 735.)] {
            paint_at_size(&ctx, &mut app, vec![], size);
            let frame = paint_at_size(&ctx, &mut app, vec![], size);
            let canvas = frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Rect(r)
                        if r.fill == egui::Color32::WHITE
                            && r.rect.top() > 130.
                            && r.rect.width() > 350.
                            && r.rect.height() > 280. =>
                    {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .expect("drawing surface");
            let mut labels = Vec::new();
            for shape in &frame.shapes {
                if let egui::Shape::Text(t) = &shape.shape
                    && canvas.contains(t.pos)
                {
                    let bounds = egui::Rect::from_min_size(t.pos, t.galley.size());
                    let name = t.galley.text();
                    assert!(
                        canvas.contains_rect(bounds),
                        "{file} {size:?} clipped {name}"
                    );
                    for &(other, rect) in &labels {
                        assert!(
                            !bounds.intersects(rect),
                            "{file} {size:?} {other} overlaps {name}"
                        );
                    }
                    labels.push((name, bounds));
                }
            }
            for name in ["O", "A", "B", "C", "C₁", "1", "2", "3", "S2", "S3", "F3"] {
                assert_eq!(
                    labels.iter().filter(|(s, _)| *s == name).count(),
                    1,
                    "{file} {size:?} {name}"
                );
            }
            for size_label in ["400 мм", "1000 мм"] {
                assert!(
                    labels.iter().any(|(s, _)| *s == size_label),
                    "{file} {size:?} {size_label}"
                );
            }
            if file == "slider-offset.diada" {
                assert!(labels.iter().any(|(s, _)| *s == "C₂"));
                assert!(labels.iter().any(|(s, _)| *s == "-200 мм"));
                let pin = rightmost_pin(&frame);
                let number = labels.iter().find(|(s, _)| *s == "3").unwrap().1;
                for shape in &frame.shapes {
                    match &shape.shape {
                        egui::Shape::LineSegment { points: [a, b], .. }
                            if (a.distance(*b) - 120.).abs() < 0.01 =>
                        {
                            assert!(!number.intersects(egui::Rect::from_two_pos(*a, *b)));
                        }
                        egui::Shape::Path(p) if !p.closed && p.points.len() == 3 => {
                            let inside = egui::Rect::from_center_size(pin, egui::Vec2::splat(8.));
                            assert!(
                                p.points.windows(2).all(|s| {
                                    !crate::drawing::label_layout::segment_intersects(
                                        s[0], s[1], inside,
                                    )
                                }),
                                "leader through hinge B: {:?}",
                                p.points
                            );
                        }
                        _ => {}
                    }
                }
            } else {
                let pins: Vec<_> = sketch_pins(&frame).collect();
                let [o, _, b] = pins.as_slice() else {
                    panic!("Expected O, A and B")
                };
                let axis = usize::from(file == "slider-horizontal.diada");
                assert!(
                    frame.shapes.iter().any(|s| {
                        let egui::Shape::LineSegment {
                            points: [a, end], ..
                        } = &s.shape
                        else {
                            return false;
                        };
                        (a[axis] - b[axis]).abs() < 0.1
                            && (end[axis] - o[axis]).abs() < 0.1
                            && (a[1 - axis] - end[1 - axis]).abs() < 0.1
                            && a[1 - axis] > b[1 - axis] + 60.
                    }),
                    "{file} {size:?} missing the 200 mm dimension beyond the rail"
                );
            }
        }
    }
}

#[test]
fn create_draw_dimension_undo_and_calculate_without_a_question() {
    let ctx = egui::Context::default();
    let mut app = Workbench::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    paint(&ctx, &mut app, vec![]);
    let first = paint(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, text_center(&first, "Создать"));
    let check = |app: &Workbench| {
        assert!(
            app.state.is_none()
                && app.draft.is_none()
                && app.structure.is_none()
                && app.edit.is_none()
                && app.pending.is_none()
        );
    };
    for (x, y) in [(160., 600.), (312., 330.), (615., 480.)] {
        click(&ctx, &mut app, egui::pos2(x, y));
        check(&app);
    }
    let open = paint(&ctx, &mut app, vec![]);
    assert!(app.can_save() && !app.sketch.as_ref().unwrap().valid());
    let direction = click(&ctx, &mut app, text_center(&open, "Ползун"));
    let complete = click(&ctx, &mut app, text_center(&direction, "0°"));
    check(&app);
    assert!(!app.sketch.as_ref().unwrap().valid());
    let complete = click(&ctx, &mut app, text_center(&complete, "Взять с эскиза"));
    assert!(
        app.sketch.as_ref().unwrap().valid(),
        "{}",
        app.sketch.as_ref().unwrap().status()
    );
    let original = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_eq!(original.0.mechanism.pairs.len(), 4);
    let undone = click(&ctx, &mut app, text_center(&complete, "Отменить"));
    assert!(!app.sketch.as_ref().unwrap().valid());
    let redone = click(&ctx, &mut app, text_center(&undone, "Повторить"));
    assert_eq!(
        app.sketch
            .as_ref()
            .unwrap()
            .committed()
            .unwrap()
            .0
            .mechanism,
        original.0.mechanism
    );
    let m = &original.0.mechanism;
    let length = m.links[m.inputs[0].0]
        .geometry
        .parameter
        .load_extended()
        .to_display_f64()
        * 1000.;
    let oa = text_center(&redone, &format!("{length:.3} мм").replace('.', ","));
    click(&ctx, &mut app, oa);
    assert!(ctx.egui_wants_keyboard_input());
    paint(&ctx, &mut app, vec![egui::Event::Text("202,8".into())]);
    press_key(&ctx, &mut app, egui::Key::Enter);
    let edited = paint(&ctx, &mut app, vec![]);
    text_center(&edited, "202,8 мм");
    check(&app);
    click(&ctx, &mut app, text_center(&edited, "Рассчитать"));
    check(&app);
    assert!(app.sketch.is_none());
    let doc = app.document.as_ref().unwrap();
    let link = doc.loaded().mechanism.inputs[0];
    assert_eq!(
        doc.answer_text(&FieldPath::LinkParameter(link)).as_deref(),
        Some("0.2028")
    );
    let reopened =
        EditableDialogue::open(&doc.current_journal().to_bytes(), "UNTITLED", &TpNumbers).unwrap();
    assert_eq!(doc.loaded().mechanism, reopened.loaded().mechanism);
    if let Some(rx) = app.receiver.take() {
        app.series = Some(rx.recv_timeout(Duration::from_secs(10)).unwrap());
    }
    assert!(!app.series.as_ref().unwrap().frames.is_empty());
}

#[test]
fn coordinate_first_entry_pastes_two_columns_and_closes_the_chain() {
    let ctx = egui::Context::default();
    let mut app = Workbench::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    paint(&ctx, &mut app, vec![]);
    let toolbar = paint(&ctx, &mut app, vec![]);
    let start = click(&ctx, &mut app, text_center(&toolbar, "Создать"));
    click(&ctx, &mut app, text_center(&start, "Ввести координаты"));
    assert!(ctx.egui_wants_keyboard_input());
    paint(
        &ctx,
        &mut app,
        vec![egui::Event::Paste("0\t0\r\n60\t80\r\n260\t60\r\n".into())],
    );
    paint(&ctx, &mut app, vec![]);
    let points = paint(&ctx, &mut app, vec![]);
    let chain = click(&ctx, &mut app, text_center(&points, "Соединить по порядку"));
    let direction = click(&ctx, &mut app, text_center(&chain, "Ползун"));
    let ready = click(&ctx, &mut app, text_center(&direction, "0°"));
    let editor = app.sketch.as_ref().unwrap();
    assert!(editor.can_calculate(), "{}", editor.status());
    click(&ctx, &mut app, text_center(&ready, "Применить"));
    assert!(app.state.is_none() && app.draft.is_none() && app.sketch.is_none());
    let doc = app.document.as_ref().unwrap();
    let m = &doc.loaded().mechanism;
    assert_eq!(
        doc.answer_text(&FieldPath::LinkParameter(m.inputs[0]))
            .as_deref(),
        Some("0.1")
    );
    assert_eq!(
        doc.answer_text(&FieldPath::GroundY(PairId(3))).as_deref(),
        Some("0.06")
    );
    assert_eq!(app.fields[0].start, "53.130102");
}

fn slider_workbench(ctx: &egui::Context) -> (Workbench, egui::FullOutput) {
    let mut app = loaded(ctx);
    app.open_sketch();
    app.sketch.as_mut().unwrap().capture("sketch-slider");
    paint(ctx, &mut app, vec![]);
    let view = paint(ctx, &mut app, vec![]);
    (app, view)
}

#[test]
fn driver_direction_changes_the_drawing_and_survives_apply_and_reopen() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let tool = click(&ctx, &mut app, text_center(&view, "Ведущее звено"));
    let turns_clockwise = |frame: &egui::FullOutput| {
        let pivot = sketch_pins(frame)
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Path(path)
                    if path.points.len() > 12
                        && path.points.iter().all(|p| p.distance(pivot) < 50.) =>
                {
                    let a = path.points[0] - pivot;
                    let b = *path.points.last()? - pivot;
                    Some(a.x * b.y > a.y * b.x)
                }
                _ => None,
            })
            .expect("rotation on the crank")
    };
    let clockwise = click(&ctx, &mut app, text_center(&tool, "По часовой"));
    let [a, b, c] = ["60°", "30°", "0°"].map(|s| text_center(&clockwise, s));
    assert!(a.x < b.x && b.x < c.x && (a.y - c.y).abs() < 0.1);
    assert!(!turns_clockwise(&tool));
    assert!(turns_clockwise(&clockwise));
    let (_, inputs) = app.sketch.as_ref().unwrap().committed().unwrap();
    let driver = &inputs[0];
    assert_eq!(driver.start, "60");
    assert_eq!(driver.motion.rate, "-1");
    assert_eq!(driver.motion.step, "-30");
    let screen = click(&ctx, &mut app, text_center(&clockwise, "Применить"));
    assert_eq!(app.fields, inputs);
    let screen = click(&ctx, &mut app, text_center(&screen, "Против часовой"));
    assert_eq!(app.fields[0].motion.rate, "1");
    assert_eq!(app.fields[0].motion.step, "30");
    click(
        &ctx,
        &mut app,
        text_center(&screen, "Редактировать механизм"),
    );
    let editor = app.sketch.as_ref().unwrap();
    assert!(!editor.modified());
    assert_eq!(editor.committed().unwrap().1, app.fields);
}

#[test]
fn driver_choice_distinguishes_the_crank_and_slider() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let tool = click(&ctx, &mut app, text_center(&view, "Ведущее звено"));
    let slider = click(&ctx, &mut app, text_center(&tool, "Ход ползуна B"));
    text_center(&slider, "Начальный ход");
    let reverse = click(&ctx, &mut app, text_center(&slider, "Против оси"));
    let (_, inputs) = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_eq!(inputs[0].name, "3");
    assert_eq!(inputs[0].motion.rate, "-1");
    assert_eq!(inputs[0].motion.step, "0");
    let crank = click(&ctx, &mut app, text_center(&reverse, "Угол OA"));
    text_center(&crank, "Начальный угол");
    let (_, inputs) = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_eq!(inputs[0].name, "1");
    assert_eq!(inputs[0].motion.rate, "1");
    assert!((inputs[0].start.parse::<f64>().unwrap() - 60.).abs() < 0.001);
}

fn slider_angle(app: &Workbench) -> f64 {
    let doc = app.sketch.as_ref().unwrap().committed().unwrap().0;
    doc.bindings
        .iter()
        .find(|b| b.path == FieldPath::GroundAngle(PairId(3)))
        .unwrap()
        .answer_text(&doc.journal)
        .parse()
        .unwrap()
}

fn sketch_pins(out: &egui::FullOutput) -> impl Iterator<Item = egui::Pos2> + '_ {
    out.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Circle(c) if c.radius == 7. && c.center.y > 150. => Some(c.center),
        _ => None,
    })
}

fn rightmost_pin(out: &egui::FullOutput) -> egui::Pos2 {
    sketch_pins(out)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("A slider pin on the canvas")
}

#[test]
fn a_sketch_can_start_with_a_slider_and_continue_with_two_links() {
    let ctx = egui::Context::default();
    let mut app = Workbench::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    paint(&ctx, &mut app, vec![]);
    let first = paint(&ctx, &mut app, vec![]);
    let start = click(&ctx, &mut app, text_center(&first, "Создать"));
    let pin = egui::pos2(655., 481.);
    click(&ctx, &mut app, text_center(&start, "Ползун"));
    let pending = click(&ctx, &mut app, pin);
    text_center(&pending, "Задать");
    escape(&ctx, &mut app);
    let e = app.sketch.as_ref().unwrap();
    assert!(!e.can_undo() && !e.can_calculate());
    let start = paint(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, text_center(&start, "Ползун"));
    let editing = click(&ctx, &mut app, pin);
    let placed = click(&ctx, &mut app, text_center(&editing, "Задать"));
    let actual = rightmost_pin(&placed);
    assert!(
        actual.distance(pin) < 0.25,
        "placed at {actual:?}, requested {pin:?}"
    );
    click(&ctx, &mut app, egui::pos2(420., 321.));
    let end = click(&ctx, &mut app, egui::pos2(247., 555.));
    let closed = click(&ctx, &mut app, text_center(&end, "Опора"));
    click(&ctx, &mut app, text_center(&closed, "Взять с эскиза"));
    let e = app.sketch.as_ref().unwrap();
    assert!(e.can_calculate(), "{}", e.status());
    let (doc, fields) = e.committed().unwrap();
    assert_eq!(doc.mechanism.formal_mobility(), 1);
    assert_eq!(doc.mechanism.pairs.len(), 4);
    assert!(!fields[0].motion.rotational);
}

#[test]
fn sketch_length_leader_reaches_the_crank_and_the_visible_text() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.sketch = Some(crate::sketch::Editor::open_example(
        "slider-horizontal.diada",
    ));
    let size = egui::vec2(1280., 820.);
    paint_at_size(&ctx, &mut app, vec![], size);
    let frame = paint_at_size(&ctx, &mut app, vec![], size);
    let pins: Vec<_> = sketch_pins(&frame).collect();
    let crank = pins[0].lerp(pins[1], 0.5);
    let text = frame
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "400 мм" => {
                Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
        .unwrap();
    let leader = frame
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Path(p)
                if !p.closed && p.points.len() == 3 && p.points[0].distance(crank) < 10. =>
            {
                Some(&p.points)
            }
            _ => None,
        })
        .expect("400 mm leader");
    assert!(leader[0].distance(crank) < 0.01, "{leader:?}");
    assert!(text.distance_to_pos(leader[2]) < 4., "{text:?} {leader:?}");
    assert_eq!(leader[1], leader[0].lerp(leader[2], 0.5));
}

#[test]
fn sketch_force_arrow_touches_the_point_or_the_hinge_outline() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    for (file, radius) in [
        ("slider-offset.diada", 3.6),
        ("slider-horizontal.diada", 7.),
    ] {
        app.sketch = Some(crate::sketch::Editor::open_example(file));
        paint(&ctx, &mut app, vec![]);
        let frame = paint(&ctx, &mut app, vec![]);
        let center = frame
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Circle(c) if c.radius == radius && c.center.y > 150. => Some(c.center),
                _ => None,
            })
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        let tip = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Path(p)
                    if p.closed
                        && p.points.len() == 3
                        && p.fill == egui::Color32::from_rgb(178, 70, 21)
                        && p.points[0].y > 150. =>
                {
                    Some(p.points[0])
                }
                _ => None,
            })
            .expect("F3 arrowhead");
        assert!(
            tip.distance(center + egui::Vec2::X * radius) < 0.01,
            "{file}: {tip:?} {center:?}"
        );
    }
}

#[test]
fn sketch_draws_a_rail_only_for_a_slider_paired_with_ground() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    for (file, expected_rails) in [("slider-horizontal.diada", 1), ("slider-pivot.diada", 0)] {
        app.sketch = Some(crate::sketch::Editor::open_example(file));
        paint(&ctx, &mut app, vec![]);
        let frame = paint(&ctx, &mut app, vec![]);
        let pin = rightmost_pin(&frame);
        let mut blocks = 0;
        let mut rails = 0;
        for shape in &frame.shapes {
            match &shape.shape {
                egui::Shape::Path(p)
                    if p.closed
                        && p.points.len() == 4
                        && p.points[0].lerp(p.points[2], 0.5).distance(pin) < 0.01 =>
                {
                    blocks += 1
                }
                egui::Shape::LineSegment { points: [a, b], .. }
                    if (a.distance(*b) - 120.).abs() < 0.01
                        && (a.lerp(*b, 0.5).distance(pin) - 20.).abs() < 0.01 =>
                {
                    rails += 1
                }
                _ => {}
            }
        }
        assert_eq!(blocks, 1, "{file}");
        assert_eq!(rails, expected_rails, "{file}");
        assert!(
            frame.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Text(t) if t.galley.text() == "3" && t.pos.distance(pin) < 70.
            )),
            "Missing slider number in {file}"
        );
    }
}

#[test]
fn alt_dragging_the_crank_pin_resizes_both_links_and_can_be_undone() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.sketch = Some(crate::sketch::Editor::open_example("slider-offset.diada"));
    paint(&ctx, &mut app, vec![]);
    let before = paint(&ctx, &mut app, vec![]);
    let pins = sketch_pins(&before).collect::<Vec<_>>();
    let start = pins[1];
    let end = start + egui::vec2(40., -25.);
    for (pos, pressed) in [(start, Some(true)), (end, None), (end, Some(false))] {
        let mut events = vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            egui::Event::PointerMoved(pos),
        ];
        if let Some(pressed) = pressed {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::ALT,
            });
        }
        paint(&ctx, &mut app, events);
    }
    paint(
        &ctx,
        &mut app,
        vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
    );
    let after = paint(&ctx, &mut app, vec![]);
    let moved = sketch_pins(&after).collect::<Vec<_>>();
    assert!(
        moved[1].distance(end) < 0.1,
        "{moved:?}, wanted A at {end:?}"
    );
    for i in [0, 2] {
        assert!(moved[i].distance(pins[i]) < 0.1);
        assert!((moved[i].distance(moved[1]) - pins[i].distance(start)).abs() > 1.);
    }
    let (_, inputs) = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_ne!(inputs[0].start, "75");
    let undone = click(&ctx, &mut app, text_center(&after, "Отменить"));
    assert!(sketch_pins(&undone).nth(1).unwrap().distance(start) < 0.1);
}

#[test]
fn rail_clicks_reorient_the_slider_and_select_it_as_an_input() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let tool = click(&ctx, &mut app, text_center(&view, "Ползун"));
    let pending = click(&ctx, &mut app, rightmost_pin(&tool) + egui::vec2(53., 20.));
    text_center(&pending, "Угол от X");
    let e = app.sketch.as_ref().unwrap();
    assert!(!e.can_calculate() && e.committed().is_none());
    escape(&ctx, &mut app);
    let view = paint(&ctx, &mut app, vec![]);
    let tool = click(&ctx, &mut app, text_center(&view, "Ведущее звено"));
    click(&ctx, &mut app, rightmost_pin(&tool) + egui::vec2(51., 20.));
    let (_, fields) = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_eq!(fields[0].name, "3");
    assert!(!fields[0].motion.rotational);
}

#[test]
fn draw_a_slot_without_opening_the_pairs_table() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    paint(&ctx, &mut app, vec![]);
    let first = paint(&ctx, &mut app, vec![]);
    let start = click(&ctx, &mut app, text_center(&first, "Создать"));
    let tool = click(&ctx, &mut app, text_center(&start, "Кулиса"));
    text_center(&tool, "Поставьте опору O");
    click(&ctx, &mut app, egui::pos2(175., 605.));
    let arm = click(&ctx, &mut app, egui::pos2(322., 335.));
    text_center(&arm, "От A до опоры");
    let placed = click(&ctx, &mut app, egui::pos2(676., 445.));
    text_center(&placed, "Кулиса B");
    text_center(&placed, "На опоре C");
    let ready = click(&ctx, &mut app, text_center(&placed, "Взять с эскиза"));
    let e = app.sketch.as_ref().unwrap();
    assert!(e.can_calculate(), "{}", e.status());
    assert!(app.state.is_none() && app.structure.is_none());
    let swap = click(&ctx, &mut app, text_center(&ready, "В шарнире A"));
    let group = |app: &Workbench| {
        let m = app
            .sketch
            .as_ref()
            .unwrap()
            .committed()
            .unwrap()
            .0
            .mechanism;
        let g = m.groups.iter().find(|g| g.input_type == b'3').unwrap();
        m.links[g.link_a.0].name.display()
    };
    assert_eq!(group(&app), "2");
    let restored = click(&ctx, &mut app, text_center(&swap, "Отменить"));
    assert_eq!(group(&app), "3");
    click(&ctx, &mut app, text_center(&restored, "Рассчитать"));
    assert!(app.sketch.is_none());
    if let Some(rx) = app.receiver.take() {
        app.series = Some(rx.recv_timeout(Duration::from_secs(10)).unwrap());
    }
    let frames = &app.series.as_ref().unwrap().frames;
    assert!(!frames.is_empty() && frames.iter().all(Result::is_ok));
}

#[test]
fn joining_the_two_arms_can_fix_an_unused_o_pair_in_one_undoable_action() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.reset();
    app.sketch = Some(crate::sketch::Editor::slot_with_spare_support());
    paint(&ctx, &mut app, vec![]);
    let first = paint(&ctx, &mut app, vec![]);
    let skip = text_center(&first, "Убрать незавершённое звено 1 в O");
    let joined = click(&ctx, &mut app, text_center(&first, "Объединить"));
    text_center(&joined, "На опоре D");
    assert!(app.sketch.as_ref().unwrap().can_calculate());
    let restored = click(&ctx, &mut app, text_center(&joined, "Отменить"));
    text_center(&restored, "Убрать O 0–1");
    assert_eq!(sketch_pins(&restored).count(), 4);
    app.sketch = Some(crate::sketch::Editor::slot_with_spare_support());
    paint(&ctx, &mut app, vec![]);
    let keep = click(&ctx, &mut app, skip);
    let joined = click(&ctx, &mut app, text_center(&keep, "Объединить"));
    assert!(!app.sketch.as_ref().unwrap().can_calculate());
    let fixed = click(&ctx, &mut app, text_center(&joined, "Убрать O 0–1"));
    text_center(&fixed, "На опоре D");
    assert!(app.sketch.as_ref().unwrap().can_calculate());
    let back = click(&ctx, &mut app, text_center(&fixed, "Отменить"));
    text_center(&back, "Убрать O 0–1");
    text_center(&back, "90°");
}

#[test]
fn replace_bc_with_a_slot_then_undo_the_conversion() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.reset();
    app.sketch = Some(crate::sketch::Editor::open_example("angle-rigid.diada"));
    paint(&ctx, &mut app, vec![]);
    let first = paint(&ctx, &mut app, vec![]);
    let tool = click(&ctx, &mut app, text_center(&first, "Кулиса"));
    let pins: Vec<_> = sketch_pins(&tool).collect();
    assert_eq!(pins.len(), 3);
    let converted = click(&ctx, &mut app, pins[1].lerp(pins[2], 0.5));
    text_center(&converted, "90°");
    text_center(&converted, "Кулиса D");
    text_center(&converted, "На опоре C");
    let e = app.sketch.as_ref().unwrap();
    assert!(e.can_calculate(), "{}", e.status());
    let sample = crate::sketch::Editor::open_example("angle-slot.diada");
    assert_eq!(
        e.committed().unwrap().0.journal.to_bytes(),
        sample.committed().unwrap().0.journal.to_bytes()
    );
    let restored = click(&ctx, &mut app, text_center(&converted, "Отменить"));
    text_center(&restored, "301,668 мм");
    assert!(app.sketch.as_ref().unwrap().status().contains("W = 0"));
    let restored = click(&ctx, &mut app, text_center(&restored, "Повторить"));
    let driver = click(&ctx, &mut app, text_center(&restored, "Ведущее звено"));
    text_center(&driver, "Угол OA");
    let analysis = click(&ctx, &mut app, text_center(&driver, "Применить"));
    text_center(&analysis, "Отсчёт по OB. Угол OA = 80°");
    let opened = click(
        &ctx,
        &mut app,
        text_center(&analysis, "Редактировать механизм"),
    );
    text_center(&opened, "Кулиса D");
    text_center(&opened, "90°");
}

#[test]
fn pick_two_rods_join_them_and_undo_the_join() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.reset();
    app.sketch = Some(crate::sketch::Editor::angle_four_bar());
    paint(&ctx, &mut app, vec![]);
    let frame = paint(&ctx, &mut app, vec![]);
    text_center(&frame, "1066,079 мм");
    let tool = click(&ctx, &mut app, text_center(&frame, "Угол"));
    let pins: Vec<_> = sketch_pins(&tool).collect();
    assert_eq!(pins.len(), 4);
    click(&ctx, &mut app, pins[0].lerp(pins[1], 0.5));
    let ready = click(&ctx, &mut app, pins[1].lerp(pins[2], 0.5));
    text_center(&ready, "Сейчас 170°");
    assert!(!app.sketch.as_ref().unwrap().valid());
    let joined = click(&ctx, &mut app, text_center(&ready, "Объединить"));
    assert_eq!(sketch_pins(&joined).count(), 3);
    text_center(&joined, "A · изгиб");
    text_center(&joined, "90°");
    text_center(&joined, "301,668 мм");
    let e = app.sketch.as_ref().unwrap();
    assert!(!e.can_calculate() && e.status().contains("W = 0"));
    let flipped = click(&ctx, &mut app, text_center(&joined, "Влево"));
    text_center(&flipped, "1263,818 мм");
    let restored = click(&ctx, &mut app, text_center(&flipped, "Отменить"));
    text_center(&restored, "301,668 мм");
    let separate = click(&ctx, &mut app, text_center(&restored, "Отменить"));
    text_center(&separate, "1066,079 мм");
    assert_eq!(sketch_pins(&separate).count(), 4);
    assert!(app.sketch.as_ref().unwrap().can_calculate());
}

#[test]
fn an_initial_angle_keeps_the_hinge_and_escape_does_not_change_the_draft() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.sketch = Some(crate::sketch::Editor::angle_four_bar());
    paint(&ctx, &mut app, vec![]);
    let mut frame = paint(&ctx, &mut app, vec![]);
    for cancel in [true, false] {
        let tool = click(&ctx, &mut app, text_center(&frame, "Угол"));
        let first = click(&ctx, &mut app, text_center(&tool, "2    AB"));
        let ready = click(&ctx, &mut app, text_center(&first, "1    OA"));
        if cancel {
            escape(&ctx, &mut app);
            assert!(!app.sketch.as_ref().unwrap().can_undo());
            frame = paint(&ctx, &mut app, vec![]);
            continue;
        }
        let initial = click(&ctx, &mut app, text_center(&ready, "Начальный угол"));
        let start = click(
            &ctx,
            &mut app,
            text_center(&initial, "Задать начальный угол"),
        );
        text_center(&start, "90°");
        text_center(&start, "301,668 мм");
        assert_eq!(sketch_pins(&start).count(), 4);
        let e = app.sketch.as_ref().unwrap();
        assert!(e.can_calculate(), "{}", e.status());
        assert_eq!(e.committed().unwrap().0.mechanism.links.len(), 4);
    }
}

#[test]
fn clicking_the_angle_edits_the_rigid_arm_without_changing_the_crank_start() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.load_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/lever-right-angle.diada"),
    );
    paint(&ctx, &mut app, vec![]);
    let view = paint(&ctx, &mut app, vec![]);
    let editing = click(&ctx, &mut app, text_center(&view, "90°"));
    text_center(&editing, "D · угол на 2");
    paint(&ctx, &mut app, vec![egui::Event::Text("60".into())]);
    press_key(&ctx, &mut app, egui::Key::Enter);
    let changed = paint(&ctx, &mut app, vec![]);
    text_center(&changed, "60°");
    let (doc, inputs) = app.sketch.as_ref().unwrap().committed().unwrap();
    assert_eq!(inputs[0].start, "55");
    assert!(
        doc.bindings
            .iter()
            .any(|b| matches!(b.path, FieldPath::PointAngle(_))
                && b.answer_text(&doc.journal) == "60")
    );
    let undone = click(&ctx, &mut app, text_center(&changed, "Отменить"));
    text_center(&undone, "90°");
    click(&ctx, &mut app, text_center(&undone, "Рассчитать"));
    if let Some(rx) = app.receiver.take() {
        app.series = Some(rx.recv_timeout(Duration::from_secs(10)).unwrap());
    }
    let frames = &app.series.as_ref().unwrap().frames;
    assert_eq!(frames.len(), 72);
    assert!(frames.iter().all(Result::is_ok));
}

#[test]
fn slider_inline_dimensions_accept_fractions_that_begin_with_zero() {
    for (file, dimension) in [
        ("slider-horizontal.diada", "200 мм"),
        ("slider-offset.diada", "-200 мм"),
    ] {
        let ctx = egui::Context::default();
        let mut app = loaded(&ctx);
        app.sketch = Some(crate::sketch::Editor::open_example(file));
        paint(&ctx, &mut app, vec![]);
        let view = paint(&ctx, &mut app, vec![]);
        let label = text_center(&view, dimension);
        click(&ctx, &mut app, label);
        for c in ["0", ",", "5"] {
            paint(&ctx, &mut app, vec![egui::Event::Text(c.into())]);
            paint(&ctx, &mut app, vec![]);
            assert!(
                ctx.egui_wants_keyboard_input(),
                "{file} lost input after {c}"
            );
        }
        let doc = app.sketch.as_ref().unwrap().committed().unwrap().0;
        assert!(
            doc.bindings
                .iter()
                .any(|b| b.answer_text(&doc.journal) == "0.0005")
        );
    }
}

#[test]
fn slider_enter_accepts_the_direction_under_the_cursor() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let tool = click(&ctx, &mut app, text_center(&view, "Ползун"));
    let editing = click(&ctx, &mut app, rightmost_pin(&tool));
    let target = rightmost_pin(&editing) + egui::vec2(80., 80.);
    paint(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
    paint(&ctx, &mut app, vec![]);
    press_key(&ctx, &mut app, egui::Key::Enter);
    let angle = slider_angle(&app);
    assert!((angle + 45.).abs() < 0.2, "{angle}");
}

#[test]
fn double_clicking_the_rail_edits_its_axis_and_escape_discards_the_preview() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let original = app.sketch.as_ref().unwrap().committed().unwrap();
    let rail = rightmost_pin(&view) + egui::vec2(52., 20.);
    click(&ctx, &mut app, rail);
    let active = click(&ctx, &mut app, rail);
    text_center(&active, "Угол от X");
    paint(&ctx, &mut app, vec![egui::Event::Text("30".into())]);
    let preview = paint(&ctx, &mut app, vec![]);
    text_center(&preview, "30°");
    text_center(&preview, "-107,079");
    escape(&ctx, &mut app);
    let editor = app.sketch.as_ref().unwrap();
    assert_eq!(
        editor.committed().unwrap().0.mechanism,
        original.0.mechanism
    );
    assert!(!editor.can_undo());
}

#[test]
fn slider_angle_can_precede_the_pin_and_reverse_without_moving_it() {
    let ctx = egui::Context::default();
    let (mut app, view) = slider_workbench(&ctx);
    let tool = click(&ctx, &mut app, text_center(&view, "Ползун"));
    let armed = click(&ctx, &mut app, text_center(&tool, "90°"));
    assert_eq!(slider_angle(&app), 0.);
    let applied = click(&ctx, &mut app, rightmost_pin(&armed));
    assert_eq!(slider_angle(&app), 90.);
    let before = rightmost_pin(&applied);
    let editing = click(&ctx, &mut app, text_center(&applied, "Ползун"));
    let down = click(&ctx, &mut app, text_center(&editing, "Развернуть"));
    assert_eq!(slider_angle(&app), -90.);
    assert!(rightmost_pin(&down).distance(before) < 0.01);
    let undo = click(&ctx, &mut app, text_center(&down, "Отменить"));
    assert_eq!(slider_angle(&app), 90.);
    let editing = click(&ctx, &mut app, text_center(&undo, "Ползун"));
    assert!(ctx.egui_wants_keyboard_input());
    paint(&ctx, &mut app, vec![egui::Event::Text("−22,5".into())]);
    let armed = paint(&ctx, &mut app, vec![]);
    text_center(&editing, "Угол от X");
    click(&ctx, &mut app, text_center(&armed, "C₁ · ось"));
    assert_eq!(slider_angle(&app), -22.5);
}

#[test]
fn inclined_guide_uses_a_direction_or_a_typed_angle_without_a_dialogue() {
    let ctx = egui::Context::default();
    let mut app = Workbench::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    paint(&ctx, &mut app, vec![]);
    let out = paint(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, text_center(&out, "Создать"));
    let b = egui::pos2(605., 470.);
    for pos in [egui::pos2(160., 600.), egui::pos2(330., 330.), b] {
        click(&ctx, &mut app, pos);
    }
    let open = paint(&ctx, &mut app, vec![]);
    let aim = click(&ctx, &mut app, text_center(&open, "Ползун"));
    text_center(&aim, "Угол от X");
    escape(&ctx, &mut app);
    let open = paint(&ctx, &mut app, vec![]);
    text_center(&open, "Взять с эскиза");
    let active = click(&ctx, &mut app, text_center(&open, "Ползун"));
    let center = rightmost_pin(&active);
    let pointed = click(&ctx, &mut app, center + egui::vec2(100., -100.));
    let drawn = click(&ctx, &mut app, text_center(&pointed, "Взять с эскиза"));
    let editor = app.sketch.as_ref().unwrap();
    assert!(editor.can_calculate(), "{}", editor.status());
    assert!(
        (slider_angle(&app) - 45.).abs() < 0.2,
        "{}",
        slider_angle(&app)
    );
    let direction = click(&ctx, &mut app, text_center(&drawn, "Ползун"));
    let reset = click(&ctx, &mut app, text_center(&direction, "0°"));
    assert_eq!(slider_angle(&app), 0.);
    click(&ctx, &mut app, text_center(&reset, "Ползун"));
    assert!(ctx.egui_wants_keyboard_input());
    paint(&ctx, &mut app, vec![egui::Event::Text("-22,5".into())]);
    press_key(&ctx, &mut app, egui::Key::Enter);
    let tilted = paint(&ctx, &mut app, vec![]);
    text_center(&tilted, "-22,5°");
    assert_eq!(slider_angle(&app), -22.5);
    assert!(app.state.is_none() && app.pending.is_none());
    click(&ctx, &mut app, text_center(&tilted, "Отменить"));
    assert_eq!(slider_angle(&app), 0.);
}

#[test]
fn choose_a_mirror_position_on_the_canvas_and_change_your_mind() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.open_sketch();
    app.sketch.as_mut().unwrap().capture("sketch-choice");
    paint(&ctx, &mut app, vec![]);
    let view = paint(&ctx, &mut app, vec![]);
    let side = click(&ctx, &mut app, text_center(&view, "A2"));
    text_center(&side, "-80");
    let back = click(&ctx, &mut app, text_center(&side, "Отменить"));
    let side = click(&ctx, &mut app, text_center(&back, "A1"));
    text_center(&side, "80");
    assert!(!app.sketch.as_ref().unwrap().can_calculate());
}

#[test]
fn driver_only_edits_keep_the_imported_journal_and_report_selection() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    let journal = app.document.as_ref().unwrap().current_journal().to_bytes();
    app.selection.points = Some(Vec::new());
    app.open_sketch();
    paint(&ctx, &mut app, vec![]);
    let view = paint(&ctx, &mut app, vec![]);
    let tool = click(&ctx, &mut app, text_center(&view, "Ведущее звено"));
    let clockwise = click(&ctx, &mut app, text_center(&tool, "По часовой"));
    click(&ctx, &mut app, text_center(&clockwise, "Применить"));
    assert_eq!(app.fields[0].motion.step, "-30");
    assert!(app.undo.is_empty() && !app.dirty);
    assert_eq!(app.selection.points, Some(Vec::new()));
    assert_eq!(
        app.document.as_ref().unwrap().current_journal().to_bytes(),
        journal
    );
    app.open_sketch();
    let editor = app.sketch.as_ref().unwrap();
    assert_eq!(editor.committed().unwrap().1[0].motion.step, "-30");
}

#[test]
fn report_filter_edits_the_active_series_in_the_side_panel() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.);
    let config = analysis::config(&app.fields, 1, false).unwrap();
    app.series = Some(analysis::calculate(
        app.model().unwrap().clone(),
        config,
        SeriesKind::Analysis,
    ));
    paint(&ctx, &mut app, vec![]);
    let view = paint(&ctx, &mut app, vec![]);
    let open = click(&ctx, &mut app, text_center(&view, "Состав отчёта"));
    let links = text_center(&open, "Остальные звенья");
    let points = text_center(&open, "Пары и точки");
    let link_checkbox = |view: &egui::FullOutput| {
        view.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if s.clip_rect.contains(links)
                        && t.pos.y > links.y
                        && t.pos.y < points.y - 12. =>
                {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("one checkbox per optional link in the right panel")
    };
    let changed = click(&ctx, &mut app, link_checkbox(&open));
    assert!(app.selection.links.is_some());
    assert!(app.selection.points.is_none());
    click(&ctx, &mut app, link_checkbox(&changed));
    assert_eq!(app.selection, ReportSelection::default());
    assert!(app.series.is_some());
}

#[test]
fn sketch_cancel_and_untouched_apply_preserve_imported_journal() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    let journal = app.document.as_ref().unwrap().current_journal().to_bytes();
    for action in ["Отмена", "Применить"] {
        paint(&ctx, &mut app, vec![]);
        let out = paint(&ctx, &mut app, vec![]);
        let editor = click(&ctx, &mut app, text_center(&out, "Редактировать механизм"));
        assert!(app.sketch.is_some());
        click(&ctx, &mut app, text_center(&editor, action));
        assert!(app.sketch.is_none() && !app.dirty);
        assert!(app.undo.is_empty());
        assert_eq!(
            app.document.as_ref().unwrap().current_journal().to_bytes(),
            journal
        );
    }
}

#[test]
fn gearbox_opens_from_toolbar_and_keeps_stages_and_mechanism_on_close() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.0);
    app.dirty = true;
    paint(&ctx, &mut app, vec![]);
    let mut view = paint(&ctx, &mut app, vec![]);
    for label in [
        "Редуктор   »",
        "+ Ступень",
        "Однорядная",
        "Двухрядная · смешанное зацепление",
        "Ряд II",
        "Подобрать",
    ] {
        let point = text_center(&view, label);
        view = click(&ctx, &mut app, point);
    }
    text_center(&view, "Подобран минимальный делительный габарит.");
    text_center(&view, "Ступень 2");
    escape(&ctx, &mut app);
    assert!(!app.gearbox.is_open());
    assert!(app.dirty && app.document.is_some() && app.undo.is_empty());
    view = paint(&ctx, &mut app, vec![]);
    view = click(&ctx, &mut app, text_center(&view, "Редуктор   »"));
    text_center(&view, "Ступень 2");
    text_center(&view, "Ряд II");
    let point = text_center(&view, "Закрыть");
    click(&ctx, &mut app, point);
    assert!(!app.gearbox.is_open());
}

#[test]
fn gearbox_combines_wave_and_worm_stages_and_remembers_the_fixed_wheel() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.0);
    paint(&ctx, &mut app, vec![]);
    let mut view = paint(&ctx, &mut app, vec![]);
    for label in [
        "Редуктор   »",
        "Волновой",
        "Гибкое",
        "+ Ступень",
        "Червячный",
    ] {
        view = click(&ctx, &mut app, text_center(&view, label));
    }
    text_center(&view, "uΣ = 2020");
    view = click(&ctx, &mut app, text_center(&view, "Ступень 1"));
    text_center(&view, "u = 101");
    view = click(&ctx, &mut app, text_center(&view, "Жёсткое"));
    text_center(&view, "uΣ = -2000");
    view = click(&ctx, &mut app, text_center(&view, "Удалить"));
    text_center(&view, "uΣ = 20");
}

#[test]
fn smirnov_button_draws_the_selected_stage_with_numeric_substitutions() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.0);
    paint(&ctx, &mut app, vec![]);
    let mut view = paint(&ctx, &mut app, vec![]);
    for label in ["Редуктор   »", "Смирнов"] {
        view = click(&ctx, &mut app, text_center(&view, label));
    }
    text_center(&view, "BB'' = 30 × 15,2 / 43,2 ≈ 10,5556 мм");
    text_center(&view, "= 60 / 10,5556 ≈ 5,6842");
    view = click(&ctx, &mut app, text_center(&view, "Параметры"));
    view = click(&ctx, &mut app, text_center(&view, "Водило H"));
    view = click(&ctx, &mut app, text_center(&view, "Метод Л. П. Смирнова"));
    text_center(&view, "uH₁ = BB'' / BB'");
    for label in ["Однорядная", "Двухрядная · два внутренних"] {
        view = click(&ctx, &mut app, text_center(&view, label));
    }
    text_center(&view, "uH₁ = CC' / CC''");
    text_center(&view, "= 60 / 1,5504 ≈ 38,7");
    view = click(&ctx, &mut app, text_center(&view, "Виллис"));
    text_center(&view, "Двухрядная · два внутренних");
    text_center(&view, "u = 38.7");
}

#[test]
fn gearbox_drawer_lurches_right_overshoots_and_stops() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    paint(&ctx, &mut app, vec![]);
    let view = paint(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, text_center(&view, "Редуктор   »"));
    let mut positions = Vec::new();
    for _ in 0..95 {
        paint(&ctx, &mut app, vec![]);
        let area = egui::AreaState::load(&ctx, egui::Id::new("planetary_calculator")).unwrap();
        positions.push(area.rect().left());
    }
    let rest = *positions.last().unwrap();
    assert!(positions[0] < 0.0 && rest > 0.0);
    assert!(positions.iter().any(|&x| x > rest + 50.0));
    assert!(positions.windows(2).any(|p| p[0] - p[1] > 5.0));
    assert!(positions.iter().rev().take(8).all(|&x| x == rest));
}

fn canvas_blank(output: &egui::FullOutput) -> egui::Pos2 {
    let canvas = output
        .shapes
        .iter()
        .filter_map(|paint| match &paint.shape {
            egui::Shape::Rect(shape)
                if shape.rect.width() > 500.0
                    && shape.rect.height() > 200.0
                    && shape.corner_radius == egui::CornerRadius::same(4) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("The actual rounded mechanism canvas must exist");
    canvas.left_top() + egui::vec2(15.0, 15.0)
}

fn table_blank(context: &egui::Context) -> egui::Pos2 {
    let panel = egui::PanelState::load(context, egui::Id::new("parameters_panel"))
        .expect("Actual parameters panel")
        .outer_rect;
    panel.right_bottom() - egui::vec2(20.0, 20.0)
}

#[derive(Debug, PartialEq)]
struct Accepted {
    document: Option<Vec<u8>>,
    model: Option<Mechanism>,
    draft: Option<Vec<u8>>,
    draft_model: Option<Mechanism>,
    dirty: bool,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
    draft_undo: usize,
    fields: Vec<InputFields>,
}
impl Accepted {
    fn read(app: &Workbench) -> Self {
        Self {
            document: app
                .document
                .as_ref()
                .map(|d| d.current_journal().to_bytes()),
            model: app.document.as_ref().map(|d| d.loaded().mechanism.clone()),
            draft: app.draft.as_ref().map(|d| d.journal().to_bytes()),
            draft_model: app.draft.as_ref().and_then(|d| d.preview().cloned()),
            dirty: app.dirty,
            undo: app
                .undo
                .iter()
                .map(|d| d.current_journal().to_bytes())
                .collect(),
            redo: app
                .redo
                .iter()
                .map(|d| d.current_journal().to_bytes())
                .collect(),
            draft_undo: app.draft_undo.len(),
            fields: app.fields.clone(),
        }
    }
    fn assert_unchanged(&self, app: &Workbench) {
        assert_eq!(
            Self::read(app),
            *self,
            "Unselect cannot accept data or create an undo entry"
        );
    }
}

#[test]
fn actual_canvas_pair_and_link_selection_clear_on_empty_click_or_escape() {
    for pair in [false, true] {
        for use_escape in [false, true] {
            let context = egui::Context::default();
            let mut app = loaded(&context);
            paint(&context, &mut app, vec![]);
            let before = paint(&context, &mut app, vec![]);
            let accepted = Accepted::read(&app);
            let points = hinges(&before);
            let at = if pair {
                points[0]
            } else {
                points[0].lerp(points[1], 0.5)
            };
            let selected = click(&context, &mut app, at);
            assert_eq!(
                app.view.selected,
                Some(if pair {
                    ObjectKey::Pair(0)
                } else {
                    ObjectKey::Link(1)
                })
            );
            accepted.assert_unchanged(&app);
            if use_escape {
                escape(&context, &mut app);
            } else {
                click(&context, &mut app, canvas_blank(&selected));
            }
            assert_eq!(app.view.selected, None);
            assert!(app.edit.is_none());
            accepted.assert_unchanged(&app);
        }
    }
}

#[test]
fn selecting_a_dimension_then_clearing_discards_only_the_unaccepted_editor() {
    for modified in [false, true] {
        for gesture in 0..3 {
            let context = egui::Context::default();
            let mut app = loaded(&context);
            paint(&context, &mut app, vec![]);
            let before = paint(&context, &mut app, vec![]);
            let accepted = Accepted::read(&app);
            let path = FieldPath::GroundX(PairId(0));
            let label = fields::describe(&path, app.model().unwrap()).0;
            click(&context, &mut app, text_center(&before, &label));
            assert!(app.edit.as_ref().is_some_and(|edit| edit.path == path));
            assert_eq!(app.view.selected, Some(ObjectKey::Pair(0)));
            if modified {
                type_answer(&context, &mut app, "0.125");
            }
            accepted.assert_unchanged(&app);
            match gesture {
                0 => {
                    let output = paint(&context, &mut app, vec![]);
                    click(&context, &mut app, canvas_blank(&output));
                }
                1 => {
                    click(&context, &mut app, table_blank(&context));
                }
                _ => escape(&context, &mut app),
            }
            assert!(
                app.edit.is_none(),
                "Gesture {gesture} must cancel the unaccepted dimension editor"
            );
            assert_eq!(app.view.selected, None);
            assert!(app.view.highlighted.is_empty());
            accepted.assert_unchanged(&app);
        }
    }
}

#[test]
fn structure_table_pair_selection_can_be_cleared_without_editing_structure() {
    for use_escape in [false, true] {
        let context = egui::Context::default();
        let mut app = loaded(&context);
        app.section = "Структура";
        paint(&context, &mut app, vec![]);
        let before = paint(&context, &mut app, vec![]);
        let panel = egui::PanelState::load(&context, egui::Id::new("parameters_panel"))
            .unwrap()
            .outer_rect;
        let pair_name = before
            .shapes
            .iter()
            .find_map(|paint| match &paint.shape {
                egui::Shape::Text(text) if text.galley.text() == "O" => {
                    let point = text.pos + text.galley.size() * 0.5;
                    panel.contains(point).then_some(point)
                }
                _ => None,
            })
            .expect("Pair O must have a real structure table row");
        let accepted = Accepted::read(&app);
        click(&context, &mut app, pair_name);
        assert_eq!(app.view.selected, Some(ObjectKey::Pair(0)));
        assert!(app.edit.is_none());
        assert!(app.structure.is_none());
        if use_escape {
            escape(&context, &mut app);
        } else {
            click(&context, &mut app, table_blank(&context));
        }
        assert_eq!(app.view.selected, None);
        assert!(app.structure.is_none());
        accepted.assert_unchanged(&app);
    }
}

#[test]
fn dragging_empty_canvas_pans_without_clearing_the_selected_object() {
    let context = egui::Context::default();
    let mut app = loaded(&context);
    paint(&context, &mut app, vec![]);
    let before = paint(&context, &mut app, vec![]);
    let selected = click(&context, &mut app, hinges(&before)[0]);
    let accepted = Accepted::read(&app);
    let start = canvas_blank(&selected);
    let pan = app.view.pan;
    paint(
        &context,
        &mut app,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let end = start + egui::vec2(35.0, 25.0);
    paint(&context, &mut app, vec![egui::Event::PointerMoved(end)]);
    paint(
        &context,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    paint(&context, &mut app, vec![]);
    assert_ne!(app.view.pan, pan);
    assert_eq!(
        app.view.selected,
        Some(ObjectKey::Pair(0)),
        "A pan gesture is not a blank click"
    );
    accepted.assert_unchanged(&app);
}

#[test]
fn clearing_manual_selection_preserves_the_required_draft_question_and_answers() {
    for use_escape in [false, true] {
        let context = egui::Context::default();
        let mut app = loaded(&context);
        let path = FieldPath::LinkParameter(LinkId(2));
        let mut draft = app.document.as_ref().unwrap().begin_edit(&path).unwrap();
        let state = draft.next(&TpNumbers).unwrap();
        app.document = None;
        app.draft = Some(draft);
        app.accept(state);
        paint(&context, &mut app, vec![]);
        let before = paint(&context, &mut app, vec![]);
        let accepted = Accepted::read(&app);
        let selected = click(&context, &mut app, hinges(&before)[0]);
        assert_eq!(app.view.selected, Some(ObjectKey::Pair(0)));
        if use_escape {
            escape(&context, &mut app);
        } else {
            click(&context, &mut app, canvas_blank(&selected));
        }
        assert_eq!(app.view.selected, None);
        assert!(
            matches!(&app.state, Some(DialogueState::Question { question, .. }) if question.path == path)
        );
        assert!(app.draft.is_some());
        accepted.assert_unchanged(&app);
    }
}

#[test]
fn cam_law_and_inputs_work_without_opening_a_sample() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.);
    paint(&ctx, &mut app, vec![]);
    let start = paint(&ctx, &mut app, vec![]);
    let mut frame = click(&ctx, &mut app, text_center(&start, "Кулачок"));
    text_center(&frame, "Введите ход толкателя.");
    assert!(
        !frame.shapes.iter().any(
            |item| matches!(&item.shape,egui::Shape::Text(t) if t.galley.text().contains("75В"))
        )
    );
    frame = click(&ctx, &mut app, text_center(&frame, "Синусоидальный"));
    for (label, input) in [
        ("Ход hB, мм", "0,021 м"),
        ("Частота n, об/мин", "300"),
        ("Допустимый [θ], °", "32"),
        ("Рабочий φр, °", "190"),
    ] {
        let y = text_center(&frame, label).y;
        click(&ctx, &mut app, egui::pos2(224., y));
        paint(&ctx, &mut app, vec![egui::Event::Text(input.into())]);
        frame = paint(&ctx, &mut app, vec![]);
    }
    text_center(&frame, "hB = 21 мм     φр = 190°     ω₁ = 31,42 рад/с");
    frame = click(&ctx, &mut app, text_center(&frame, "Рассчитать"));
    text_center(&frame, "Кинематические диаграммы");
    frame = click(&ctx, &mut app, text_center(&frame, "‹ Назад"));
    frame = click(&ctx, &mut app, text_center(&frame, "Кулачок"));
    text_center(&frame, "0,021 м");
    text_center(&frame, "Кинематические диаграммы");
    frame = click(&ctx, &mut app, text_center(&frame, "Новое"));
    text_center(&frame, "Своё условие");
    text_center(&frame, "Введите ход толкателя.");
    frame = click(&ctx, &mut app, text_center(&frame, "Вернуть"));
    text_center(&frame, "0,021 м");
}

#[test]
fn cam_workflow_preserves_the_open_sketch_and_its_dirty_flag() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    ctx.global_style_mut(|s| s.animation_time = 0.);
    app.open_sketch();
    app.sketch.as_mut().unwrap().capture("sketch-slider");
    app.dirty = true;
    let original = app
        .sketch
        .as_ref()
        .unwrap()
        .committed()
        .unwrap()
        .0
        .mechanism;
    paint(&ctx, &mut app, vec![]);
    let start = paint(&ctx, &mut app, vec![]);
    let mut frame = click(&ctx, &mut app, text_center(&start, "Кулачок"));
    assert!(app.cam.is_open() && !app.gearbox.is_open());
    text_center(&frame, "Своё условие");
    frame = click(&ctx, &mut app, text_center(&frame, "Примеры"));
    frame = click(&ctx, &mut app, text_center(&frame, "75В   Коромысло"));
    for (tab, label) in [
        ("ОДР и размеры", "ОДР III"),
        ("I  Против часовой", "ОДР I"),
        ("II  По часовой", "ОДР II"),
        ("I  Поступательный", "Подобрать смещение e"),
        ("III  Пересечение", "ОДР III"),
        ("Профили", "Обращение движения"),
        ("Движение механизма", "τ"),
        ("Угол давления", "К максимуму"),
        ("Формулы", "Расчёт с подстановкой"),
        ("Таблица", "Сохранить CSV…"),
        ("Лист 4", "Сохранить SVG…"),
        ("+", "150%"),
        ("Вписать", "100%"),
        ("Диаграммы", "Кинематические диаграммы"),
        ("Пуск", "Пауза"),
        ("Пауза", "Пуск"),
    ] {
        frame = click(&ctx, &mut app, text_center(&frame, tab));
        text_center(&frame, label);
    }
    escape(&ctx, &mut app);
    assert!(!app.cam.is_open());
    assert!(app.dirty);
    assert_eq!(
        app.sketch
            .as_ref()
            .unwrap()
            .committed()
            .unwrap()
            .0
            .mechanism,
        original
    );
}

#[test]
fn cam_sheet_wheel_zoom_is_confined_to_the_drawing() {
    let ctx = egui::Context::default();
    let mut app = loaded(&ctx);
    app.cam.select_capture("cam-sheet", 0, &ctx);
    paint(&ctx, &mut app, vec![]);
    let scroll = |point| {
        vec![
            egui::Event::PointerMoved(point),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., 6.),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    paint(&ctx, &mut app, scroll(egui::pos2(113., 305.)));
    let frame = paint(&ctx, &mut app, vec![]);
    text_center(&frame, "100%");
    paint(&ctx, &mut app, scroll(egui::pos2(630., 405.)));
    let frame = paint(&ctx, &mut app, vec![]);
    text_center(&frame, "102%");
    let frame = click(&ctx, &mut app, text_center(&frame, "Вписать"));
    text_center(&frame, "100%");
}

#[test]
fn cam_buttons_and_sheet_fit_the_smallest_supported_window() {
    for editing in [false, true] {
        let ctx = egui::Context::default();
        let mut app = loaded(&ctx);
        if editing {
            app.open_sketch();
        }
        let size = egui::vec2(840., 560.);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        paint_at_size(&ctx, &mut app, vec![], size);
        let frame = paint_at_size(&ctx, &mut app, vec![], size);
        let launcher = text_center(&frame, "Кулачок");
        assert!(screen.shrink(27.).contains(launcher), "{launcher:?}");
        app.cam.select_capture("cam-sheet", 0, &ctx);
        paint_at_size(&ctx, &mut app, vec![], size);
        let frame = paint_at_size(&ctx, &mut app, vec![], size);
        for button in ["‹ Назад", "Сохранить SVG…", "Пуск", "Реверс", "1:1"]
        {
            let at = text_center(&frame, button);
            assert!(screen.contains(at), "{button} {at:?}");
        }
    }
}
