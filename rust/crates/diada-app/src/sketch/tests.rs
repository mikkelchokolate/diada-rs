use super::{compile::Review, model::*};
use crate::analysis::InputFields;
use diada_core::*;
use diada_io::*;

impl super::Editor {
    pub(crate) fn open_example(file: &str) -> Self {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples")
            .join(file);
        Self::open(&path).unwrap()
    }
}

fn checked(d: &mut Draft) -> Review {
    let r = Review::check(d, "Test");
    assert!(r.ready.is_some(), "{:?}", r.errors);
    let doc = r.ready.as_ref().unwrap();
    let loaded = load_dialogue(&doc.journal, "Test", &TpNumbers).unwrap();
    assert_eq!(doc.mechanism, loaded.mechanism);
    r
}
#[test]
fn three_clicks_and_a_slider_produce_a_real_mechanism() {
    let mut d = Draft::default();
    let o = d.add_anchor([0., 0.]);
    let a = d.extend(o, None, [100., 170.]);
    let b = d.extend(a, None, [330., 80.]);
    assert!(Review::check(&mut d, "Test").ready.is_none());
    d.slider(b, 0., &Review::default());
    d.values.insert(Key::Length("1".into()), "202,8".into());
    d.values.insert(Key::Length("2".into()), "242.3".into());
    d.values.insert(Key::Start("1".into(), true), "60".into());
    d.values.insert(Key::Y("C".into()), "80".into());
    let r = checked(&mut d);
    assert_eq!(r.groups, vec![["2", "3"]]);
    let m = r.pose.expect("75В assembles");
    assert_eq!(m.formal_mobility(), 1);
    let [x, y] = m.pairs[2].state.display_xy();
    assert!((x - 0.324).abs() < 0.0002);
    assert!((y - 0.08).abs() < 1e-8);
    assert_eq!(m.pairs[3].kind, PairKind::Prismatic);
    assert_eq!(m.pairs[3].name.display(), "C");
    d.values
        .insert(Key::Branch("2".into(), "3".into()), "-".into());
    let mirror = checked(&mut d).pose.unwrap();
    assert!(mirror.pairs[2].state.display_xy()[0] < 0.);
}
#[test]
fn a_four_bar_closes_on_the_drawn_side() {
    let mut d = Draft::default();
    let o = d.add_anchor([0., 0.]);
    let a = d.extend(o, None, [60., 80.]);
    let b = d.extend(a, None, [260., 80.]);
    let c = d.extend(b, None, [320., 0.]);
    d.fix(c);
    Review::check(&mut d, "Test").use_sketch(&mut d);
    let r = checked(&mut d);
    assert!(r.pose.is_some(), "{:?}", r.warning);
    assert!(
        distance(d.xy("B").unwrap(), [260., 80.]) < 0.0001,
        "{:?}",
        d.xy("B")
    );
}
fn partial() -> Draft {
    let mut d = Draft::template(true);
    d.clear_dimensions();
    d.values.insert(Key::X("A".into()), "60".into());
    d.values.insert(Key::Y("A".into()), "80".into());
    d
}
#[test]
fn partial_geometry_does_not_take_missing_values_from_pixels() {
    let mut d = partial();
    for pos in [[340., 80.], [-10., 23.]] {
        d.pairs[2].xy = Some(pos);
        let r = Review::check(&mut d, "partial");
        assert_eq!(r.value(&d, &Key::Length("1".into())), Some("100"));
        assert_eq!(r.value(&d, &Key::Length("2".into())), None);
        assert!(r.ready.is_none());
        assert!(r.missing.contains(&Key::Y("C".into())));
        assert!(!d.values.contains_key(&Key::Length("1".into())));
    }
}
#[test]
fn xy_data_alone_can_solve_both_lengths_and_slider_location() {
    let mut d = partial();
    d.values.insert(Key::X("B".into()), "260".into());
    d.values.insert(Key::Y("B".into()), "60".into());
    let r = checked(&mut d);
    assert_eq!(r.value(&d, &Key::Y("C".into())), Some("60"));
    assert_eq!(r.value(&d, &Key::Length("2".into())), Some("200.997512"));
    assert!(r.pose.is_some());
    assert!(distance(d.xy("B").unwrap(), [260., 60.]) < 0.001);
    d.values.insert(Key::Length("1".into()), "120".into());
    let r = Review::check(&mut d, "conflict");
    assert!(r.ready.is_none());
    assert!(r.errors[0].1.contains("100") && r.errors[0].1.contains("120"));
}
#[test]
fn exact_zero_and_unknown_are_distinct_and_solved_values_can_be_retracted() {
    let mut d = partial();
    d.values.insert(Key::Y("C".into()), "0".into());
    d.values.insert(Key::Length("2".into()), "100".into());
    let r = checked(&mut d);
    let bx = Key::X("B".into());
    assert!((number(r.value(&d, &bx).unwrap()).unwrap() - 120.).abs() < 0.001);
    d.values.insert(Key::Y("C".into()), "?".into());
    let r = Review::check(&mut d, "missing");
    assert_eq!(r.value(&d, &bx), None);
    assert!(!r.missing.is_empty() && r.ready.is_none());
}
#[test]
fn ambiguous_coordinates_stay_open_until_the_side_is_selected() {
    let mut d = partial();
    d.values.remove(&Key::Y("A".into()));
    d.values.insert(Key::Length("1".into()), "100".into());
    let r = Review::check(&mut d, "both");
    let choice = &r.choices[0];
    assert_eq!(choice.points, [[60., 80.], [60., -80.]]);
    assert_eq!(r.value(&d, &Key::Y("A".into())), None);
    for (n, y) in [("1", "80"), ("2", "-80")] {
        d.values.insert(choice.key(), n.into());
        let next = Review::check(&mut d, "both");
        assert_eq!(next.value(&d, &Key::Y("A".into())), Some(y));
    }
    d.values.insert(Key::X("A".into()), "110".into());
    let invalid = Review::check(&mut d, "outside");
    assert!(
        invalid
            .errors
            .iter()
            .any(|(_, e)| e.contains("пересечения"))
    );
}
#[test]
fn intersection_of_two_lengths_and_one_coordinate_can_give_a_unique_point() {
    let mut d = partial();
    d.values.remove(&Key::Y("A".into()));
    d.values.insert(Key::X("B".into()), "120".into());
    d.values.insert(Key::Y("B".into()), "80".into());
    d.values.insert(Key::Length("1".into()), "100".into());
    d.values.insert(Key::Length("2".into()), "60".into());
    let r = checked(&mut d);
    assert_eq!(r.value(&d, &Key::Y("A".into())), Some("80"));
    assert!(r.choices.is_empty());
}
#[test]
fn save_unfinished_sketch_resume_and_export() {
    let path = std::env::temp_dir().join(format!("diada-xy-test-{}.diada", std::process::id()));
    let mut e = super::Editor::new(None);
    e.draft = partial();
    e.refresh();
    assert!(!e.valid() && e.changed());
    assert!(e.save_project(&path.with_extension("DI")).is_err());
    e.save_project(&path).unwrap();
    assert!(e.modified() && !e.changed());
    let mut again = super::Editor::open(&path).unwrap();
    assert!(!again.valid() && !again.changed());
    assert_eq!(again.draft, e.draft);
    assert_eq!(
        again.review.value(&again.draft, &Key::Length("1".into())),
        Some("100")
    );
    again.draft.values.insert(Key::X("B".into()), "260".into());
    again.draft.values.insert(Key::Y("B".into()), "60".into());
    again.refresh();
    assert!(again.valid() && again.changed());
    again.save_project(&path).unwrap();
    let restored = super::Editor::open(&path).unwrap();
    let (doc, _) = restored.committed().unwrap();
    assert_eq!(
        doc.mechanism,
        load_dialogue(&doc.journal, &doc.mechanism.title, &TpNumbers)
            .unwrap()
            .mechanism
    );
    std::fs::remove_file(path).unwrap();
}
#[test]
fn all_fixture_types_and_loads_survive_the_sheet() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures");
    let mut cases = vec![root.join("diada-v320-derived/SCENE.DI")];
    for folder in ["diada-v320-derived", "diada-v320-edge-runtime"] {
        for item in std::fs::read_dir(root.join(folder)).unwrap() {
            let file = item.unwrap().path().join("SCENE.DI");
            if file.is_file() {
                cases.push(file);
            }
        }
    }
    for file in cases {
        let bytes = std::fs::read(&file).unwrap();
        let journal = Journal::from_bytes(&bytes);
        assert!(super::structure::recover_groups(&journal, "Test").is_none());
        let original = load_dialogue(&journal, "Test", &TpNumbers).unwrap();
        let mut d = Draft::import(&original, &InputFields::for_model(&original.mechanism));
        let r = Review::check(&mut d, "Test");
        assert!(r.ready.is_some(), "{file:?} {:?} {:?}", r.errors, r.missing);
        for field in &r.inputs {
            let (base, _) = r
                .driver_pair(&d, &field.name)
                .unwrap_or_else(|| panic!("{file:?}"));
            assert_eq!(
                field.motion.rotational,
                base.kind == PairKind::Revolute,
                "{file:?}"
            );
        }
        let rebuilt = r.ready.unwrap().mechanism;
        assert_eq!(rebuilt, original.mechanism, "{file:?}");
    }
}

#[test]
fn rebuild_missing_group_list_in_archival_backup() {
    let original = include_bytes!(
        "../../../../../tests/fixtures/diada-v320/mechanisms/crank-slider-5link-dialog-backup.DI"
    );
    let journal = Journal::from_bytes(original);
    let recovered = super::structure::recover_groups(&journal, "Test").unwrap();
    assert_eq!(journal.to_bytes(), original);
    let mut d = Draft::import(&recovered, &InputFields::for_model(&recovered.mechanism));
    assert_eq!(d.groups.len(), 2);
    assert_eq!(
        checked(&mut d).ready.unwrap().mechanism,
        recovered.mechanism
    );
}
#[test]
fn guides_can_be_drawn_and_rotated_through_a_known_pin() {
    let mut d = partial();
    d.values.insert(Key::X("B".into()), "260".into());
    d.values.insert(Key::Y("B".into()), "60".into());
    let pin = [260., 60.];
    for degrees in [30., 90., 135., -45., 13.75, 179.5, 270., 0.] {
        d.slider(2, degrees, &Review::default());
        let r = checked(&mut d);
        assert!(r.pose.is_some(), "{degrees} {:?}", r.warning);
        assert_eq!(d.pairs.len(), 4);
        assert!(
            distance(d.xy("B").unwrap(), pin) < 0.001,
            "{degrees} {:?}",
            d.xy("B")
        );
        let doc = r.ready.unwrap();
        assert_eq!(
            doc.mechanism,
            load_dialogue(&doc.journal, "Test", &TpNumbers)
                .unwrap()
                .mechanism
        );
    }
}
#[test]
fn a_new_inclined_slider_takes_its_intercept_from_data() {
    let mut d = Draft::default();
    let o = d.add_anchor([0., 0.]);
    let a = d.extend(o, None, [60., 80.]);
    let b = d.extend(a, None, [321., 100.]);
    d.slider(b, 45., &Review::default());
    let r = Review::check(&mut d, "sketch");
    let (x, y) = (Key::X("C".into()), Key::Y("C".into()));
    assert!(r.value(&d, &x).is_none() || r.value(&d, &y).is_none());
    d.paste_xy("A", "60\t80\n260\t60").unwrap();
    let r = checked(&mut d);
    let cx = number(r.value(&d, &x).unwrap()).unwrap();
    let cy = number(r.value(&d, &y).unwrap()).unwrap();
    assert!((cy - cx + 200.).abs() < 1e-5);
    assert!(distance(d.xy("B").unwrap(), [260., 60.]) < 0.001);
}

#[test]
fn rename_delete_and_invalid_paste_keep_only_intended_inputs() {
    let mut d = partial();
    let prior = d.clone();
    assert!(d.paste_xy("A", "200;900\n20;aaa").is_err());
    assert_eq!(prior, d);
    d.pairs[1].name = "K".into();
    d.rename_point("A", "K");
    assert_eq!(d.values.get(&Key::X("K".into())).unwrap(), "60");
    assert!(!d.values.contains_key(&Key::X("A".into())));
    d.values.insert(Key::Length("2".into()), "300".into());
    d.detach_link("2");
    assert!(!d.values.contains_key(&Key::Length("2".into())));
    assert_eq!(d.fresh_link(), "2");
    assert_eq!(d.values.get(&Key::Y("K".into())).unwrap(), "80");
}

#[test]
fn the_slider_can_drive_the_same_mechanism_and_keep_its_location() {
    let mut d = Draft::template(true);
    let r = checked(&mut d);
    let pin = d.xy("B").unwrap();
    r.change_driver(&mut d, "3");
    d.drivers[0] = "3".into();
    let slider = checked(&mut d);
    assert!(!slider.inputs[0].motion.rotational);
    let travel = number(&slider.inputs[0].start).unwrap() * 1000.;
    assert!((travel - pin[0]).abs() < 0.001);
    assert!(distance(d.xy("B").unwrap(), pin) < 0.001);
    let mut rough = partial();
    let r = Review::check(&mut rough, "sketch");
    r.change_driver(&mut rough, "3");
    assert!(!rough.values.contains_key(&Key::Start("3".into(), false)));
}
#[test]
fn entered_coordinates_can_define_the_angle_of_a_guide() {
    let mut d = partial();
    d.values.remove(&Key::Guide("C".into()));
    d.paste_xy("B", "260;60\n0;-200").unwrap();
    let r = checked(&mut d);
    assert_eq!(r.value(&d, &Key::Guide("C".into())), Some("45"));
    assert!(distance(d.xy("B").unwrap(), [260., 60.]) < 0.001);
}

#[test]
fn an_unknown_moment_keeps_the_geometry_but_blocks_the_force_calculation() {
    let mut d = Draft::template(true);
    d.forces = true;
    let moment = Key::Moment("2".into());
    let initial = checked(&mut d);
    assert_eq!(initial.value(&d, &moment), Some("0"));
    for raw in ["?", ""] {
        d.edit_value(&moment, raw);
        let r = Review::check(&mut d, "Test");
        assert_eq!(r.value(&d, &moment), None);
        assert!(r.missing.contains(&moment));
        assert!(r.pose.is_some() && r.ready.is_none());
        d.edit_value(&moment, "0");
        assert!(checked(&mut d).ready.unwrap().mechanism.force_analysis);
    }
}
#[test]
fn a_force_point_can_be_placed_before_the_load_is_known() {
    let mut d = Draft::template(true);
    d.forces = true;
    d.extras.push(Extra {
        name: "F2".into(),
        kind: PairKind::ForcePoint,
        owner: "2".into(),
    });
    d.edit_value(&Key::Radius("2".into(), "F2".into()), "100");
    d.edit_value(&Key::Angle("2".into(), "F2".into()), "0");
    let r = Review::check(&mut d, "Test");
    assert!(r.ready.is_none() && r.missing.contains(&Key::Force("F2".into())));
    let preview = r.pose.unwrap();
    let f = preview
        .pairs
        .iter()
        .find(|p| p.name.display() == "F2")
        .unwrap();
    d.edit_value(&Key::Force("F2".into()), "100");
    d.edit_value(&Key::Direction("F2".into()), "−90");
    let complete = checked(&mut d).pose.unwrap();
    let loaded = complete
        .pairs
        .iter()
        .find(|p| p.kind == PairKind::ForcePoint)
        .unwrap();
    assert_eq!(f.state.display_xy(), loaded.state.display_xy());
    assert_eq!(loaded.state.rx.load_extended().to_display_f64(), 100.);
}
#[test]
fn reopening_uses_the_current_start_even_when_the_di_bytes_did_not_change() {
    let mut e = super::Editor::new(None);
    e.preview_example(true);
    let sheet = e.remember();
    let (doc, mut fields) = e.committed().unwrap();
    fields[0].start = "22.5".into();
    fields[0].motion.rate = "-3".into();
    fields[0].motion.acceleration = "4.5".into();
    fields[0].motion.step = "-7.5".into();
    let mut reopened = super::Editor::new(Some((&doc, &fields)));
    reopened.restore_inputs(&sheet, &fields);
    assert!(!reopened.modified());
    assert_eq!(reopened.committed().unwrap().1, fields);
    fields[0].motion.set_reversed(false);
    reopened.restore_inputs(&reopened.remember(), &fields);
    assert_eq!(reopened.committed().unwrap().1, fields);
    assert!(!reopened.modified());
}

#[test]
fn driver_project_keeps_the_clockwise_series_out_of_the_di_journal() {
    use crate::analysis::{config, parse};
    let path = std::env::temp_dir().join(format!("diada-motion-{}.diada", std::process::id()));
    let mut editor = super::Editor::new(None);
    editor.preview_example(true);
    let journal = editor.committed().unwrap().0.journal.to_bytes();
    editor.capture("sketch-drive-cw");
    editor.save_project(&path).unwrap();
    let reopened = super::Editor::open(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    let (doc, fields) = reopened.committed().unwrap();
    assert_eq!(doc.journal.to_bytes(), journal);
    assert_eq!(reopened.positions(), 3);
    let config = config(&fields, reopened.positions(), false).unwrap();
    let frames = doc.mechanism.sample_kinematics(&config).unwrap();
    assert_eq!(frames.len(), 3);
    for (frame, expected) in frames.iter().zip(["60", "30", "0"]) {
        assert_eq!(frame.inputs[0].position, parse(expected).unwrap());
        assert_eq!(frame.inputs[0].rate, parse("-10").unwrap());
    }
    let cycle = doc
        .mechanism
        .original_motion_configs(config.inputs[0].rate, None, AnalysisMode::Kinematics)
        .unwrap();
    assert_eq!(cycle[0].inputs[0].step, parse("-5").unwrap());
    assert_eq!(cycle[0].inputs[0].rate, parse("-1").unwrap());
}

#[test]
fn driver_slider_changes_coordinates_without_reversing_travel_in_world_space() {
    let mut editor = super::Editor::new(None);
    editor.capture("sketch-drive-slide");
    let mut motion = editor.draft.motion_for("3", false);
    motion.rate = "0,125".into();
    motion.acceleration = "-0.5".into();
    motion.step = "2,5".into();
    editor.draft.motion.insert("3".into(), motion);
    editor.refresh();
    for sign in [1., -1., 1.] {
        let field = &editor.review.inputs[0];
        let series = field.series().unwrap();
        let value = |x: Real48| x.load_extended().to_display_f64();
        assert!((value(series.step) - sign * 0.0025).abs() < 1e-10);
        assert_eq!(value(series.rate), sign * 0.125);
        assert_eq!(value(series.rate_derivative), sign * -0.5);
        editor.set_axis(2, if sign > 0. { 180. } else { 0. });
        editor.refresh();
    }
}

#[test]
fn driver_signs_are_independent_for_two_inputs() {
    let input =
        include_bytes!("../../../../../tests/fixtures/diada-v320-derived/two-inputs-b/SCENE.DI");
    let source = load_dialogue(&Journal::from_bytes(input), "Two", &TpNumbers).unwrap();
    let mut fields = InputFields::for_model(&source.mechanism);
    assert_eq!(fields.len(), 2);
    fields[1].motion.rate = "+2,5".into();
    fields[1].motion.acceleration = "−4".into();
    fields[1].motion.step = "5e-1".into();
    fields[1].motion.set_reversed(true);
    let editor = super::Editor::new(Some((&source, &fields)));
    let (_, inputs) = editor.committed().unwrap();
    assert_eq!(inputs[0].motion.rate, "1");
    assert_eq!(inputs[0].motion.step, "30");
    assert_eq!(inputs[1].motion.rate, "-2,5");
    assert_eq!(inputs[1].motion.acceleration, "−4");
    assert_eq!(inputs[1].motion.step, "-5e-1");
    let second = inputs[1].series().unwrap();
    assert_eq!(second.step, crate::analysis::parse("-0.5").unwrap());
    assert_eq!(second.rate, crate::analysis::parse("-2.5").unwrap());
}

#[test]
fn driver_invalid_rate_blocks_a_series_and_keeps_the_drawing_available() {
    let mut editor = super::Editor::new(None);
    editor.capture("sketch-drive-cw");
    editor.draft.motion.get_mut("1").unwrap().rate = "-".into();
    editor.refresh();
    assert!(editor.valid() && editor.review.pose.is_some());
    assert!(!editor.can_calculate());
    assert!(editor.status().contains("«-»"));
}

#[test]
fn resume_partial_dimensions_without_promoting_unknowns_to_zero() {
    let doc = checked(&mut Draft::template(true)).ready.unwrap();
    let rod = doc
        .mechanism
        .links
        .iter()
        .position(|l| l.name.display() == "2")
        .unwrap();
    let mut source = DialogueController::resume(doc.journal, "Test");
    source.next(&TpNumbers).unwrap();
    let DialogueState::Question { preview, .. } = source
        .rewind(&FieldPath::LinkParameter(LinkId(rod)), &TpNumbers)
        .unwrap()
    else {
        panic!("missing rod length")
    };
    let e = super::Editor::resume_dimensions(&source, &preview);
    assert_eq!(e.draft.value(&Key::Length("1".into())), 202.8);
    assert_eq!(e.review.value(&e.draft, &Key::Length("2".into())), None);
    assert!(!e.valid() && !e.changed());
}
#[test]
fn rotating_an_imported_guide_keeps_the_pin_when_the_assembly_sign_changes() {
    let (doc, fields) = {
        let mut e = super::Editor::new(None);
        e.preview_example(true);
        e.committed().unwrap()
    };
    let mut e = super::Editor::new(Some((&doc, &fields)));
    let pin = e.draft.xy("B").unwrap();
    for degrees in [125., 15., -120., 270., 0.] {
        e.set_axis(2, degrees);
        e.refresh();
        assert!(e.can_calculate(), "{}", e.status());
        assert!(
            distance(e.draft.xy("B").unwrap(), pin) < 0.001,
            "{degrees} {:?}",
            e.draft.xy("B")
        );
    }
}

#[test]
fn rotating_a_rough_slider_does_not_lock_an_unknown_coordinate_to_zero() {
    let mut d = partial();
    d.slider(2, 90., &Review::default());
    let r = Review::check(&mut d, "Test");
    assert_eq!(r.value(&d, &Key::Y("C".into())), Some("0"));
    assert_eq!(r.value(&d, &Key::X("C".into())), None);
    assert_eq!(r.value(&d, &Key::X("B".into())), None);
    d.slider(2, 20., &Review::default());
    let r = Review::check(&mut d, "Test");
    assert_eq!(r.value(&d, &Key::X("C".into())), Some("0"));
    assert_eq!(r.value(&d, &Key::Y("C".into())), None);
    assert!(!d.values.contains_key(&Key::Y("C".into())));
}

#[test]
fn reverse_guide_keeps_reference_and_pin_and_round_trips_signed_offsets() {
    for driving in [false, true] {
        let mut d = Draft::template(true);
        let x = Key::X("C".into());
        let y = Key::Y("C".into());
        let offset = Key::Offset("3".into());
        let start = Key::Start("3".into(), false);
        d.values.insert(x.clone(), "42.25".into());
        d.values.insert(offset.clone(), "17.25".into());
        let initial = checked(&mut d);
        let b = d.xy("B").unwrap();
        if driving {
            initial.change_driver(&mut d, "3");
            d.drivers[0] = "3".into();
            d.groups.clear();
        }
        let mut e = super::Editor::from_draft("Test".to_owned(), d, false);
        let travel = e.draft.value(&start);
        for (angle, sign) in [(-180., -1.), (0., 1.)] {
            e.set_axis(2, angle);
            e.refresh();
            assert!(
                e.can_calculate(),
                "driver={driving} {angle}: {}",
                e.status()
            );
            assert_eq!(e.draft.value(&x), 42.25);
            assert_eq!(e.draft.value(&y), 80.);
            assert_eq!(e.draft.value(&offset), sign * 17.25);
            assert_eq!(e.draft.value(&start), sign * travel);
            assert!(
                distance(e.draft.xy("B").unwrap(), b) < 0.001,
                "driver={driving} {:?}",
                e.draft.xy("B")
            );
            let (doc, fields) = e.committed().unwrap();
            let reloaded = load_dialogue(&doc.journal, "Test", &TpNumbers).unwrap();
            assert_eq!(doc.mechanism, reloaded.mechanism);
            let imported = Draft::import(&reloaded, &fields);
            assert_eq!(imported.value(&offset), sign * 17.25);
            let slider = doc
                .mechanism
                .links
                .iter()
                .position(|l| l.name.display() == "3")
                .unwrap();
            let magnitude = doc
                .bindings
                .iter()
                .find(|b| b.path == FieldPath::LinkParameter(LinkId(slider)))
                .unwrap();
            assert_eq!(number(&magnitude.answer_text(&doc.journal)), Some(0.01725));
        }
    }
}

#[test]
fn reverse_guide_preserves_attached_points_on_and_off_the_axis() {
    for offset in ["0", "25"] {
        let mut d = Draft::template(true);
        d.values.insert(Key::Offset("3".into()), offset.into());
        d.extras.push(Extra {
            name: "D".into(),
            kind: PairKind::Point,
            owner: "3".into(),
        });
        d.edit_value(&Key::Radius("3".into(), "D".into()), "80");
        d.edit_value(&Key::Angle("3".into(), "D".into()), "35");
        let mut e = super::Editor::from_draft("Test".into(), d, false);
        let position = |editor: &super::Editor| {
            editor
                .review
                .pose
                .as_ref()
                .unwrap()
                .pairs
                .iter()
                .find(|p| p.name.display() == "D")
                .unwrap()
                .state
                .display_xy()
        };
        let initial = position(&e);
        for angle in [180., 0.] {
            e.set_axis(2, angle);
            e.refresh();
            assert!(e.can_calculate(), "{}", e.status());
            assert!(
                distance(initial, position(&e)) < 1e-6,
                "offset {offset}, {angle}°"
            );
        }
    }
}

#[test]
fn reversing_a_slider_does_not_change_the_angles_of_loads_at_the_pin() {
    let mut e = super::Editor::open_example("slider-horizontal.diada");
    e.set_axis(2, 180.);
    e.refresh();
    assert!(e.can_calculate(), "{}", e.status());
    for name in ["S3", "F3"] {
        assert_eq!(e.draft.value(&Key::Angle("3".into(), name.into())), 0.);
    }
    assert_eq!(e.draft.value(&Key::Direction("F3".into())), 180.);
}

#[test]
fn confirming_an_inferred_guide_angle_records_it_as_input() {
    let mut d = partial();
    let guide = Key::Guide("C".into());
    d.values.remove(&guide);
    d.paste_xy("B", "260;60\n100;-100").unwrap();
    let mut e = super::Editor::from_draft("Test".into(), d, false);
    assert_eq!(e.axis_angle(2), Some(45.));
    assert!(!e.draft.values.contains_key(&guide));
    e.set_axis(2, 45.);
    e.refresh();
    assert_eq!(e.draft.values[&guide], "45");
    assert!(e.can_calculate(), "{}", e.status());
}

#[test]
fn reversing_an_inferred_angle_preserves_the_supplied_reference_point() {
    let mut d = partial();
    d.values.remove(&Key::Guide("C".into()));
    d.paste_xy("B", "260;60\n100;-100").unwrap();
    let mut e = super::Editor::from_draft("Test".into(), d, false);
    assert_eq!(e.axis_angle(2), Some(45.));
    e.set_axis(2, -135.);
    e.refresh();
    assert_eq!(e.review.point(&e.draft, "C"), Some([100., -100.]));
    assert_eq!(e.axis_angle(2), Some(-135.));
    assert!(e.can_calculate(), "{}", e.status());
}

#[test]
fn rotating_a_slider_keeps_the_computed_offset_as_a_computed_value() {
    let mut d = partial();
    let offset = Key::Offset("3".into());
    d.values.remove(&offset);
    d.paste_xy("B", "260;60\n0;80").unwrap();
    let mut e = super::Editor::from_draft("Test".into(), d, false);
    assert_eq!(e.review.value(&e.draft, &offset), Some("20"));
    e.set_axis(2, 90.);
    e.refresh();
    assert!(!e.draft.values.contains_key(&offset));
    assert_eq!(e.review.value(&e.draft, &offset), Some("20"));
    assert!(e.can_calculate(), "{}", e.status());
}

#[test]
fn reversing_a_rough_slider_leaves_unspecified_values_unknown() {
    let mut d = partial();
    d.values.remove(&Key::Offset("3".into()));
    d.slider(2, -180., &Review::default());
    assert!(!d.values.contains_key(&Key::Offset("3".into())));
    assert!(!d.values.contains_key(&Key::Y("C".into())));
    assert!(!d.values.contains_key(&Key::X("B".into())));
    assert!(Review::check(&mut d, "Test").ready.is_none());
}

#[test]
fn both_arms_of_a_rigid_lever_keep_the_entered_angle_for_a_full_turn() {
    use crate::analysis::{SeriesKind, calculate, config};
    let mut editor = super::Editor::open_example("lever-right-angle.diada");
    let angle = Key::Angle("2".into(), "D".into());
    assert_eq!(editor.draft.value(&angle), 90.);
    for degrees in [90., 60., -90.] {
        editor.draft.edit_value(&angle, &degrees.to_string());
        editor.refresh();
        assert!(editor.can_calculate(), "{}", editor.status());
        let (doc, inputs) = editor.committed().unwrap();
        let series = calculate(
            doc.mechanism,
            config(&inputs, 72, false).unwrap(),
            SeriesKind::Analysis,
        );
        assert_eq!(series.frames.len(), 72);
        let mut initial = None;
        for frame in series.frames {
            let m = frame.unwrap().mechanism;
            let [a, b, d] = ["A", "B", "D"].map(|name| {
                m.pairs
                    .iter()
                    .find(|p| p.name.display() == name)
                    .unwrap()
                    .state
                    .display_xy()
            });
            let delta = bearing(a, d) - bearing(a, b) - degrees;
            let error = (delta + 180.).rem_euclid(360.) - 180.;
            assert!(error.abs() < 1e-4, "angle error {error}°");
            assert!((error - *initial.get_or_insert(error)).abs() < 1e-8);
            assert!((distance(a, b) - 0.2).abs() < 1e-7);
            assert!((distance(a, d) - 0.1).abs() < 1e-9);
        }
    }
}

#[test]
fn the_three_slider_examples_have_equivalent_motion_for_a_full_turn() {
    use crate::analysis::{SeriesKind, calculate, config};
    let trajectory = |file: &str| {
        let e = super::Editor::open_example(file);
        assert!(e.can_calculate(), "{file}: {}", e.status());
        let (doc, mut inputs) = e.committed().unwrap();
        inputs[0].motion.step = "5".into();
        let config = config(&inputs, 72, true).unwrap();
        let series = calculate(doc.mechanism, config, SeriesKind::Analysis);
        assert_eq!(series.frames.len(), 72);
        series
            .frames
            .into_iter()
            .map(|frame| {
                let m = frame.unwrap().mechanism;
                m.pairs
                    .iter()
                    .find(|q| q.name.display() == "B")
                    .unwrap()
                    .state
                    .display_xy()
            })
            .collect::<Vec<_>>()
    };
    let horizontal = trajectory("slider-horizontal.diada");
    let down = trajectory("slider-down.diada");
    let offset = trajectory("slider-offset.diada");
    let mut max_error_mm: f64 = 0.;
    for (i, &[x, y]) in horizontal.iter().enumerate() {
        assert!((y - 0.2).abs() < 1e-8);
        let error = distance([x, y], offset[i]).max(distance([y, -x], down[i]));
        max_error_mm = max_error_mm.max(error * 1000.);
    }
    assert!(max_error_mm < 0.001, "maximum deviation {max_error_mm} mm");
}
