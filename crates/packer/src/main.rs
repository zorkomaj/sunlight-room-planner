//! Converts the extracted furniture packs into the models bundled with the site.
//!
//! `cargo run -p sunroom-packer --release -- [<extracted root> <output dir>] [--sheet <dir>]`

mod labels;
mod packs;
mod sheet;
mod thumbs;

use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use packs::{PACKS, Pack};
use serde_json::{Value, json};
use sunroom_import::{Extras, Options, decode_mesh, encode_mesh, import_with};

pub struct Model {
    name: String,
    label: String,
    category: &'static str,
    size: [f32; 3],
    baked: Vec<u8>,
    triangles: usize,
}

fn main() -> ExitCode {
    match run() {
        Ok(0) => ExitCode::SUCCESS,
        Ok(failed) => {
            eprintln!("{failed} model(s) failed to import");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<usize, Box<dyn Error>> {
    let mut args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let mut sheets = None;
    if let Some(i) = args.iter().position(|a| a.as_os_str() == "--sheet") {
        if i + 1 >= args.len() {
            return Err("--sheet needs a folder".into());
        }
        sheets = Some(args.remove(i + 1));
        args.remove(i);
    }
    let root = args.first().cloned().unwrap_or_else(|| "packs-src/extracted".into());
    let out = args.get(1).cloned().unwrap_or_else(|| "docs/models".into());
    fs::create_dir_all(&out)?;

    let mut index = Vec::new();
    let mut categories: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut failed, mut total) = (0, 0);
    for pack in PACKS {
        let (models, errors) = convert(pack, &root.join(pack.folder))?;
        failed += errors;
        let mut data = Vec::new();
        let mut entries: Vec<Value> = Vec::new();
        for m in &models {
            // Rounded to millimetres so the JSON stays short.
            let size = m.size.map(|v| (f64::from(v) * 1000.0).round() / 1000.0);
            let mut entry = json!({
                "name": m.name, "label": m.label, "category": m.category, "size": size,
                "offset": data.len(), "length": m.baked.len(), "triangles": m.triangles,
            });
            if let Some(mount) = labels::mount(&m.label, m.size[1]) {
                entry["mount"] = mount.into();
            }
            entries.push(entry);
            data.extend_from_slice(&m.baked);
            *categories.entry(m.category).or_default() += 1;
        }
        let file = format!("{}.bin", pack.id);
        fs::write(out.join(&file), &data)?;
        let triangles: usize = models.iter().map(|m| m.triangles).sum();
        println!("{}: {} models, {triangles} triangles, {} bytes", pack.id, models.len(), data.len());
        total += data.len();
        // Drawn from the written bytes, as the app will read them.
        let data = fs::read(out.join(&file))?;
        let mut offset = 0;
        let mut meshes = Vec::new();
        for m in &models {
            meshes.push((decode_mesh(&data[offset..offset + m.baked.len()])?, m.size));
            offset += m.baked.len();
        }
        index.push(json!({
            "id": pack.id, "title": pack.title, "author": pack.author, "license": "CC0 1.0",
            "url": pack.url, "file": file, "hash": content_hash(&data),
            "thumbs": thumbs::write(&out, pack.id, &meshes)?, "models": entries,
        }));
        if let Some(dir) = &sheets {
            let labelled: Vec<_> =
                meshes.into_iter().zip(&models).map(|((mesh, size), m)| (mesh, m.label.as_str(), size)).collect();
            sheet::write(dir, pack.id, &labelled)?;
        }
    }
    let presets: Vec<_> = sunroom_catalog::presets()
        .iter()
        .map(|p| Ok((sunroom_catalog::preset_mesh(p.name).ok_or("a preset has no mesh")?, p.size)))
        .collect::<Result<_, &str>>()?;
    let presets = json!({ "thumbs": thumbs::write(&out, "presets", &presets)? });
    let json = serde_json::to_string(&json!({ "version": 1, "presets": presets, "packs": index }))?;
    fs::write(out.join("index.json"), &json)?;
    for c in sunroom_catalog::CATEGORIES {
        if let Some(n) = categories.get(c) {
            println!("  {c}: {n}");
        }
    }
    println!("meshes {total} bytes, index.json {} bytes", json.len());
    Ok(failed)
}

/// All wanted models of one pack, sorted, and the number that failed.
fn convert(pack: &Pack, root: &Path) -> Result<(Vec<Model>, usize), Box<dyn Error>> {
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.sort();
    let mut models = Vec::new();
    let mut seen = HashSet::new();
    let mut warnings: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut skipped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut failed = 0;
    let in_model_folder = |p: &Path| p.parent().and_then(Path::file_name).is_some_and(|n| n == pack.models);
    for path in files.iter().filter(|p| in_model_folder(p) && p.extension().is_some_and(|e| e == pack.extension)) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if let Some((_, reason)) = pack.exclude.iter().find(|(prefix, _)| name.starts_with(prefix)) {
            skipped.entry(reason).or_default().push(name);
            continue;
        }
        let bytes = fs::read(path)?;
        let extras = extras(pack, path, &files)?;
        let factor = pack.overrides.iter().find(|(p, _)| name.starts_with(p)).map_or(1.0, |o| o.1);
        let options = Options { up_axis_z: false, unit_scale: Some(pack.scale * factor) };
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut imported = match import_with(&file_name, &bytes, &Extras { files: &extras }, &options) {
            Ok(imported) => imported,
            Err(e) => {
                eprintln!("FAILED {}/{name}: {e}", pack.id);
                failed += 1;
                continue;
            }
        };
        for w in imported.warnings {
            warnings.entry(w).or_default().push(name.clone());
        }
        if pack.linear_colors {
            for c in &mut imported.mesh.tri_colors {
                *c = c.map(to_srgb);
            }
        }
        if pack.turned {
            for p in &mut imported.mesh.positions {
                (p.x, p.z) = (-p.x, -p.z);
            }
        }
        let baked = encode_mesh(&imported.mesh);
        // The same shape at another size is a different model.
        if !seen.insert((baked.clone(), imported.size.map(f32::to_bits))) {
            skipped.entry("exact duplicate").or_default().push(name);
            continue;
        }
        models.push(Model {
            label: labels::label(&name, pack.heads, pack.drop_prefix, pack.renames),
            category: labels::category(&name),
            size: imported.size,
            triangles: imported.triangles,
            baked,
            name,
        });
    }
    if models.is_empty() {
        return Err(format!("no models found for {} under {}", pack.id, root.display()).into());
    }
    let order = |c: &str| sunroom_catalog::CATEGORIES.iter().position(|x| *x == c);
    models.sort_by(|a, b| (order(a.category), &a.label, &a.name).cmp(&(order(b.category), &b.label, &b.name)));
    for (reason, names) in &skipped {
        println!("{}: skipped {} ({reason}): {}", pack.id, names.len(), names.join(", "));
    }
    for (warning, names) in &warnings {
        println!("{}: warning \"{warning}\" for {} model(s), e.g. {}", pack.id, names.len(), names[0]);
    }
    Ok((models, failed))
}

/// The files a model refers to: its .mtl, or its .bin and the pack's atlas.
fn extras(pack: &Pack, model: &Path, files: &[PathBuf]) -> std::io::Result<Vec<(String, Vec<u8>)>> {
    let mut wanted = Vec::new();
    if pack.extension == "obj" {
        wanted.push(model.with_extension("mtl"));
    } else {
        wanted.push(model.with_extension("bin"));
        wanted.extend(files.iter().filter(|p| p.extension().is_some_and(|e| e == "png") && p.parent().and_then(Path::file_name).is_some_and(|n| n == "texture" || n == "gltf")).cloned());
    }
    wanted
        .into_iter()
        .filter(|p| p.is_file())
        .map(|p| Ok((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), fs::read(p)?)))
        .collect()
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// FNV-1a of a written file; the app adds it to the address so that a cached copy from another
/// build is not used.
fn content_hash(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}
