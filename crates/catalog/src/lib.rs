//! Built-in furniture and household presets as low-poly meshes generated in code.

mod builder;
mod furniture;
mod household;

use builder::M;
use glam::Vec3;
use sunroom_scene::Mesh;

/// A catalogue entry.
pub struct Preset {
    /// Stable id; never rename.
    pub name: &'static str,
    pub label: &'static str,
    /// One of [`CATEGORIES`].
    pub category: &'static str,
    /// Natural full extents in metres: [width (x), height (y), depth (z)].
    pub size: [f32; 3],
}

const BASIC: &str = "Basic shapes";
const TABLES: &str = "Tables & desks";
const SEATING: &str = "Seating";
const BEDS: &str = "Beds";
const STORAGE: &str = "Storage";
const PLANTS: &str = "Plants";
const LIGHTING: &str = "Lighting";
const KITCHEN: &str = "Kitchen";
const BATHROOM: &str = "Bathroom";
const ELECTRONICS: &str = "Electronics";
const STRUCTURE: &str = "Structure";
const DECOR: &str = "Decor";

/// Categories in display order.
pub const CATEGORIES: &[&str] =
    &[BASIC, TABLES, SEATING, BEDS, STORAGE, PLANTS, LIGHTING, KITCHEN, BATHROOM, ELECTRONICS, STRUCTURE, DECOR];

type Model = fn(&mut M, [f32; 3]);

macro_rules! catalogue {
    ($($name:literal, $label:literal, $cat:ident, [$w:literal, $h:literal, $d:literal], $module:ident :: $model:ident;)*) => {
        const PRESETS: &[Preset] = &[$(Preset { name: $name, label: $label, category: $cat, size: [$w, $h, $d] }),*];
        const MODELS: &[Model] = &[$($module::$model),*];
    };
}

catalogue! {
    "cube", "Cube", BASIC, [0.5, 0.5, 0.5], furniture::cube;
    "tall_block", "Tall block", BASIC, [0.5, 1.8, 0.5], furniture::cube;
    "flat_slab", "Flat slab", BASIC, [1.2, 0.1, 0.8], furniture::cube;
    "cylinder", "Cylinder", BASIC, [0.5, 0.8, 0.5], furniture::cylinder;
    "sphere", "Sphere", BASIC, [0.5, 0.5, 0.5], furniture::sphere;
    "wedge", "Wedge ramp", BASIC, [0.8, 0.4, 1.2], furniture::wedge;
    "low_platform", "Low platform", BASIC, [2.0, 0.2, 1.5], furniture::cube;

    "office_desk", "Office desk", TABLES, [1.4, 0.75, 0.7], furniture::office_desk;
    "standing_desk", "Standing desk", TABLES, [1.4, 1.1, 0.7], furniture::standing_desk;
    "corner_desk", "Corner desk", TABLES, [1.6, 0.75, 1.4], furniture::corner_desk;
    "dining_table_4", "Dining table (4 seats)", TABLES, [1.2, 0.75, 0.8], furniture::dining_table;
    "dining_table_6", "Dining table (6 seats)", TABLES, [1.8, 0.75, 0.9], furniture::dining_table;
    "round_dining_table", "Round dining table", TABLES, [1.1, 0.75, 1.1], furniture::round_table;
    "coffee_table", "Coffee table", TABLES, [1.1, 0.45, 0.6], furniture::coffee_table;
    "side_table", "Side table", TABLES, [0.45, 0.55, 0.45], furniture::side_table;
    "console_table", "Console table", TABLES, [1.2, 0.8, 0.35], furniture::console_table;
    "workbench", "Workbench", TABLES, [1.6, 1.45, 0.65], furniture::workbench;
    "picnic_table", "Picnic bench table", TABLES, [1.8, 0.75, 1.5], furniture::picnic_table;

    "dining_chair", "Dining chair", SEATING, [0.45, 0.9, 0.5], furniture::dining_chair;
    "office_chair", "Office chair", SEATING, [0.65, 1.15, 0.65], furniture::office_chair;
    "armchair", "Armchair", SEATING, [0.9, 0.85, 0.85], furniture::armchair;
    "sofa_2_seat", "Two-seat sofa", SEATING, [1.6, 0.85, 0.9], furniture::sofa_two;
    "sofa_3_seat", "Three-seat sofa", SEATING, [2.2, 0.85, 0.9], furniture::sofa_three;
    "corner_sofa", "Corner sofa", SEATING, [2.5, 0.82, 1.9], furniture::corner_sofa;
    "stool", "Stool", SEATING, [0.35, 0.45, 0.35], furniture::stool;
    "bar_stool", "Bar stool", SEATING, [0.4, 0.75, 0.4], furniture::bar_stool;
    "bench", "Bench", SEATING, [1.2, 0.45, 0.35], furniture::bench;
    "bean_bag", "Bean bag", SEATING, [0.9, 0.7, 0.9], furniture::bean_bag;
    "footstool", "Footstool", SEATING, [0.6, 0.42, 0.45], furniture::footstool;

    "single_bed", "Single bed", BEDS, [0.96, 0.95, 2.05], furniture::single_bed;
    "double_bed", "Double bed", BEDS, [1.46, 1.0, 2.1], furniture::double_bed;
    "king_bed", "King bed", BEDS, [1.86, 1.1, 2.15], furniture::king_bed;
    "bunk_bed", "Bunk bed", BEDS, [1.0, 1.7, 2.05], furniture::bunk_bed;
    "cot", "Cot", BEDS, [0.66, 0.95, 1.26], furniture::cot;
    "nightstand", "Nightstand", BEDS, [0.45, 0.55, 0.4], furniture::nightstand;

    "bookshelf_tall", "Tall bookshelf", STORAGE, [0.8, 2.0, 0.3], furniture::bookshelf_tall;
    "bookshelf_low", "Low bookshelf", STORAGE, [1.0, 0.8, 0.3], furniture::bookshelf_low;
    "wardrobe", "Wardrobe", STORAGE, [1.2, 2.1, 0.6], furniture::wardrobe;
    "chest_of_drawers", "Chest of drawers", STORAGE, [0.8, 1.0, 0.45], furniture::chest_of_drawers;
    "sideboard", "Sideboard", STORAGE, [1.6, 0.75, 0.45], furniture::sideboard;
    "tv_stand", "TV stand", STORAGE, [1.5, 0.5, 0.4], furniture::tv_stand;
    "wall_shelf", "Wall shelf", STORAGE, [0.9, 0.3, 0.24], furniture::wall_shelf;
    "shoe_rack", "Shoe rack", STORAGE, [0.8, 0.5, 0.3], furniture::shoe_rack;
    "filing_cabinet", "Filing cabinet", STORAGE, [0.4, 1.0, 0.6], furniture::filing_cabinet;
    "storage_box", "Storage box", STORAGE, [0.55, 0.35, 0.4], furniture::storage_box;

    "plant_small", "Small potted plant", PLANTS, [0.25, 0.35, 0.25], household::small_plant;
    "plant_bushy", "Bushy plant", PLANTS, [0.6, 0.8, 0.6], household::bushy_plant;
    "plant_tall", "Tall floor plant", PLANTS, [0.7, 1.7, 0.7], household::tall_plant;
    "plant_palm", "Palm plant", PLANTS, [1.1, 1.6, 1.1], household::palm_plant;
    "plant_trailing", "Trailing plant on stand", PLANTS, [0.45, 1.2, 0.45], household::trailing_plant;
    "herb_planter", "Herb planter", PLANTS, [0.6, 0.32, 0.18], household::herb_planter;
    "cactus", "Cactus", PLANTS, [0.35, 0.7, 0.24], household::cactus;

    "floor_lamp", "Floor lamp", LIGHTING, [0.45, 1.6, 0.45], household::floor_lamp;
    "table_lamp", "Table lamp", LIGHTING, [0.3, 0.5, 0.3], household::table_lamp;
    "arc_floor_lamp", "Arc floor lamp", LIGHTING, [1.4, 1.9, 0.35], household::arc_lamp;
    "pendant_lamp", "Pendant lamp on stand", LIGHTING, [0.9, 1.9, 0.54], household::pendant_lamp;

    "base_cabinet", "Base cabinet", KITCHEN, [0.6, 0.9, 0.6], household::base_cabinet;
    "kitchen_counter", "Kitchen counter run", KITCHEN, [2.4, 0.9, 0.62], household::kitchen_counter;
    "kitchen_island", "Kitchen island", KITCHEN, [1.8, 0.92, 0.95], household::kitchen_island;
    "fridge", "Fridge", KITCHEN, [0.6, 1.45, 0.65], household::fridge;
    "fridge_freezer", "Fridge-freezer", KITCHEN, [0.6, 2.0, 0.65], household::fridge_freezer;
    "oven_stove", "Oven and stove", KITCHEN, [0.6, 0.9, 0.62], household::oven_stove;
    "sink_unit", "Sink unit", KITCHEN, [1.0, 1.15, 0.62], household::sink_unit;
    "dishwasher", "Dishwasher", KITCHEN, [0.6, 0.85, 0.6], household::dishwasher;
    "microwave", "Microwave", KITCHEN, [0.5, 0.3, 0.38], household::microwave;
    "bar_counter", "Bar counter", KITCHEN, [1.6, 1.1, 0.6], household::bar_counter;

    "bathtub", "Bathtub", BATHROOM, [1.7, 0.72, 0.75], household::bathtub;
    "shower", "Shower with glass side", BATHROOM, [0.9, 2.05, 0.9], household::shower;
    "toilet", "Toilet", BATHROOM, [0.38, 0.8, 0.66], household::toilet;
    "washbasin", "Pedestal washbasin", BATHROOM, [0.6, 1.0, 0.48], household::washbasin;
    "washing_machine", "Washing machine", BATHROOM, [0.6, 0.85, 0.6], household::washing_machine;
    "towel_radiator", "Towel radiator", BATHROOM, [0.5, 1.2, 0.12], household::towel_radiator;

    "tv", "Flat TV", ELECTRONICS, [1.23, 0.78, 0.25], household::tv;
    "monitor", "Computer monitor", ELECTRONICS, [0.61, 0.46, 0.2], household::monitor;
    "laptop", "Laptop", ELECTRONICS, [0.34, 0.23, 0.29], household::laptop;
    "desktop_tower", "Desktop tower", ELECTRONICS, [0.21, 0.45, 0.45], household::desktop_tower;
    "speaker", "Speaker", ELECTRONICS, [0.22, 0.9, 0.28], household::speaker;
    "upright_piano", "Upright piano", ELECTRONICS, [1.5, 1.2, 0.62], household::upright_piano;

    "partition_wall", "Partition wall", STRUCTURE, [2.0, 2.4, 0.1], household::partition_wall;
    "half_wall", "Half-height wall", STRUCTURE, [1.5, 1.1, 0.14], household::half_wall;
    "square_column", "Square column", STRUCTURE, [0.35, 2.4, 0.35], household::square_column;
    "round_column", "Round column", STRUCTURE, [0.35, 2.4, 0.35], household::round_column;
    "ceiling_beam", "Ceiling beam", STRUCTURE, [3.0, 0.2, 0.15], household::ceiling_beam;
    "door_leaf", "Open door", STRUCTURE, [0.9, 2.05, 0.12], household::door_leaf;
    "stair_flight", "Stair flight", STRUCTURE, [0.95, 2.4, 3.2], household::stairs;
    "radiator", "Radiator", STRUCTURE, [1.0, 0.65, 0.1], household::radiator;
    "fireplace", "Fireplace", STRUCTURE, [1.4, 1.15, 0.45], household::fireplace;

    "rug", "Rug", DECOR, [2.0, 0.015, 1.4], household::rug;
    "floor_mirror", "Floor mirror", DECOR, [0.6, 1.7, 0.3], household::floor_mirror;
    "coat_stand", "Coat stand", DECOR, [0.55, 1.75, 0.55], household::coat_stand;
    "laundry_basket", "Laundry basket", DECOR, [0.45, 0.6, 0.45], household::laundry_basket;
    "waste_bin", "Waste bin", DECOR, [0.3, 0.45, 0.3], household::waste_bin;
    "room_divider", "Room divider screen", DECOR, [1.5, 1.75, 0.3], household::screen_divider;
    "aquarium", "Aquarium", DECOR, [1.0, 1.25, 0.4], household::aquarium;
    "pet_bed", "Pet bed", DECOR, [0.7, 0.25, 0.55], household::pet_bed;
    "bicycle", "Bicycle", DECOR, [1.7, 1.05, 0.55], household::bicycle;
    "exercise_mat", "Exercise mat", DECOR, [1.8, 0.1, 0.62], household::exercise_mat;
    "treadmill", "Treadmill", DECOR, [0.8, 1.35, 1.7], household::treadmill;
}

/// All presets, grouped by category.
pub fn presets() -> &'static [Preset] {
    PRESETS
}

/// Look a preset up by its id.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

/// The preset's mesh in the unit box: x and z in [-0.5, 0.5], y in [0, 1].
/// The front faces +z.
pub fn preset_mesh(name: &str) -> Option<Mesh> {
    let i = PRESETS.iter().position(|p| p.name == name)?;
    let mut m = M::default();
    MODELS[i](&mut m, PRESETS[i].size);
    let mut mesh = m.mesh;
    normalise(&mut mesh);
    Some(mesh)
}

fn bounds(mesh: &Mesh) -> (Vec3, Vec3) {
    mesh.positions.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)))
}

/// Move and scale the bounding box onto the unit box.
fn normalise(mesh: &mut Mesh) {
    let (lo, hi) = bounds(mesh);
    let scale = Vec3::ONE / (hi - lo).max(Vec3::splat(1e-6));
    let origin = Vec3::new((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0);
    for p in &mut mesh.positions {
        *p = (*p - origin) * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_preset_is_well_formed() {
        let mut names = HashSet::new();
        for info in presets() {
            let name = info.name;
            assert!(names.insert(name), "duplicate {name}");
            assert!(preset(name).is_some(), "{name}");
            assert!(CATEGORIES.contains(&info.category), "{name}");
            assert!(info.size.iter().all(|&s| s > 0.01 && s < 6.0), "{name}");
            let mesh = preset_mesh(name).expect(name);
            let tris = mesh.indices.len() / 3;
            assert_eq!(mesh.indices.len() % 3, 0, "{name}");
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.positions.len()), "{name}");
            assert_eq!((mesh.tri_colors.len(), mesh.tri_tags.len()), (tris, tris), "{name}");
            assert!(tris <= 800, "{name}: {tris} triangles");
            assert!(mesh.positions.iter().all(|p| p.is_finite()), "{name}");
            let (lo, hi) = bounds(&mesh);
            assert!(lo.abs_diff_eq(Vec3::new(-0.5, 0.0, -0.5), 1e-4), "{name}: {lo}");
            assert!(hi.abs_diff_eq(Vec3::new(0.5, 1.0, 0.5), 1e-4), "{name}: {hi}");
        }
    }

    /// Connected component of every triangle: triangles sharing a corner position are joined.
    fn components(mesh: &Mesh) -> Vec<usize> {
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let mut parent: Vec<usize> = (0..mesh.indices.len() / 3).collect();
        let mut seen: Vec<(Vec3, usize)> = Vec::new();
        for (t, tri) in mesh.indices.chunks(3).enumerate() {
            for &i in tri {
                let p = mesh.positions[i as usize];
                match seen.iter().find(|(q, _)| q.distance(p) <= 1e-5) {
                    Some(&(_, other)) => {
                        let (a, b) = (root(&mut parent, t), root(&mut parent, other));
                        parent[a] = b;
                    }
                    None => seen.push((p, t)),
                }
            }
        }
        (0..parent.len()).map(|t| root(&mut parent, t)).collect()
    }

    #[test]
    fn winding_faces_outward() {
        let mut inverted = Vec::new();
        for info in presets() {
            let mesh = preset_mesh(info.name).expect(info.name);
            let at = |i: u32| mesh.positions[i as usize];
            let mut volumes = std::collections::HashMap::new();
            for (t, c) in mesh.indices.chunks(3).zip(components(&mesh)) {
                // Measured from a corner of the component, so open parts do not depend on the origin.
                let (o, sum) = volumes.entry(c).or_insert((at(t[0]), 0.0));
                *sum += (at(t[0]) - *o).dot((at(t[1]) - *o).cross(at(t[2]) - *o)) / 6.0;
            }
            if volumes.values().any(|&(_, v)| v < -1e-7) {
                inverted.push(info.name);
            }
        }
        assert!(inverted.is_empty(), "inside-out parts in {inverted:?}");
    }
}
