//! Synthetic unreviewed schemas: these fixtures grant no non-corpus schema acceptance.
use super::*;
use risen_formats::bounds;

const CLASSES: [&str; 6] = ["eCEditorEntityPropertySet", "eCVegetationBrush_PS",
    "gCDummyVisualBase_PS", "gCEditorEntityPropertySet", "gCEntityDummyVisual_PS", "gCPropertyDummyVisual_PS"];

fn append(l: &mut Lrent, class: &str, mode: u32) {
    let strings = &mut l.archive.strings;
    let mut enum_bytes = 201u16.to_le_bytes().to_vec();
    enum_bytes.extend(mode.to_le_bytes());
    let fields = vec![prop(strings, "Mode", "bTPropertyContainer<enum eEVegetationBrushMode>", enum_bytes),
        prop(strings, "Size", "float", floats(&[17.])),
        prop(strings, "RubberRadius", "float", floats(&[31.]))];
    // Deliberately only a version word, not a claimed complete editor-class frame.
    let o = object(strings, class, 1, ClassData::Raw(vec![1, 0]), fields);
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {
        unknown: 1, magic: 0xdeadc0de, object: o,
    });
}

#[test]
fn editor_callbacks_cannot_turn_unreviewed_inputs_into_complete_or_fallback_contributions() {
    for class in CLASSES {
        for mode in [0, 1, 2, u32::MAX] {
            let mut l = layer(&["gCEffect_PS"]);
            append(&mut l, class, mode);
            let before = l.write();
            let got = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
                &mut |_: &str, _: &str| panic!("unreviewed editor callback must not load a resource")).unwrap();
            assert!(got.approximate, "{class}/{mode}");
            assert_eq!(got.local_box, [0.; 6], "{class}/{mode}");
            assert_eq!(got.sources, ["gCEffect_PS.origin (native zero-point boundary)"]);
            assert_eq!(l.write(), before);
            let t = template(&l);
            let bytes = t.write();
            let read = Tple::read(&bytes).unwrap();
            let got = bounds::template_bounds(&read, |_, _| panic!("must not load")).unwrap();
            assert!(got.approximate);
            assert_eq!(got.local_box, [0.; 6]);
            assert_eq!(read.write(), bytes);
            assert_eq!(Lrent::read(&before).unwrap().write(), before);
        }
    }
}

#[test]
fn unresolved_editor_only_bounds_keep_diagnostic_cube_distinct_from_native_fallback() {
    for class in CLASSES {
        let mut l = layer(&[]);
        append(&mut l, class, 1);
        let got = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
            &mut |_: &str, _: &str| panic!("must not load")).unwrap();
        assert!(got.approximate);
        assert_eq!(got.local_box, [-50., -50., -50., 50., 50., 50.]);
        assert_eq!(got.sources, ["default 1 m cube (unresolved bounds)"]);
        assert_ne!(got.local_box, [-100., -100., -100., 100., 100., 100.]);
    }
}

#[test]
fn retained_editor_callbacks_refuse_structural_layer_and_template_changes_without_mutation() {
    for class in CLASSES {
        let mut l = layer(&["eCMesh_PS"]);
        append(&mut l, class, 1);
        let before = l.write();
        let mut source = layer(&["eCMesh_PS"]);
        let file = intern(&mut source.archive.strings, "changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap()
            .props.list[0].value = file.0.to_le_bytes().to_vec();
        let edits = [Edit::Replace(donor(&source, "eCMesh_PS"))];
        let error = ps::plan_layer(&l, 1, &edits, &mut Assets::default()).unwrap_err();
        assert!(error.contains(class), "{class}: {error}");
        assert_eq!(l.write(), before);
        let t = template(&l);
        let bytes = t.write();
        let error = ps::plan_template(&t, &edits, &mut Assets::default()).unwrap_err();
        assert!(error.contains(class), "{class}: {error}");
        assert_eq!(t.write(), bytes);
    }
}
