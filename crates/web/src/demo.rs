//! The L-shaped room of the `demo=l` test hook.

use sunroom_scene::{Object, ObjectKind, Scene, Section, Side, Window};

pub fn l_room() -> Scene {
    let sections = vec![
        Section { id: 1, x: 0.0, z: 0.0, w: 5.0, d: 4.0, h: 2.6 },
        Section { id: 2, x: 5.0, z: 0.0, w: 3.0, d: 3.0, h: 3.4 },
    ];
    let mut scene = Scene { sections, ..Scene::default() };
    let window = |id, section, offset, width, height| Window {
        id,
        section,
        side: Side::South,
        offset,
        width,
        height,
        sill: 0.8,
    };
    scene.windows = vec![window(3, 1, 1.4, 2.2, 1.4), window(4, 2, 0.8, 1.4, 2.0)];
    scene.next_id = 5;
    let presets = [
        ("office_desk", [2.6, 0.0, 3.1], 180.0),
        ("plant_tall", [4.5, 0.0, 3.4], 0.0),
        ("bookshelf_tall", [7.8, 0.0, 1.2], -90.0),
        ("sofa_3_seat", [1.6, 0.0, 0.55], 0.0),
        ("office_chair", [2.4, 0.0, 2.4], 20.0),
        ("round_dining_table", [6.3, 0.0, 1.6], 0.0),
    ];
    for (name, pos, rot_y_deg) in presets {
        let Some(preset) = sunroom_catalog::preset(name) else { continue };
        let object = Object {
            name: preset.label.into(),
            kind: ObjectKind::Preset { name: name.into() },
            pos,
            rot_y_deg,
            size: preset.size,
            color: [1.0; 3],
            ..Object::default()
        };
        scene.add_object(object);
    }
    scene
}
