//! Plugins as files to share: a plugin of a project or a library as a pack of its own ([`pack`]), and the
//! plugins of a pack someone shared ([`from_file`]); a plugin put into a project ([`install`], [`install_from`])
//! and taken out ([`remove`]). What a plugin is and adding it to a game is the engine's (`rustpg_engine::plugins`).

use std::path::Path;

use anyhow::{bail, Context, Result};
use rustpg_engine::plugins::{plugin_dir, read_def, PluginDef, PluginRef, PLUGIN_FILE};
use rustpg_engine::project::Project;

/// The plugin `plugins/<id>` of `root` as the bytes of a pack of its own (`.rpgpack`,
/// `crate::packs::Pack::of_plugin`): what a plugin is shared as.
pub fn pack(root: &Path, id: &str) -> Result<Vec<u8>> {
    let dir = plugin_dir(root, id);
    if !dir.join(PLUGIN_FILE).is_file() {
        bail!("{} has no {PLUGIN_FILE}", dir.display());
    }
    let def = read_def(root, id)?;
    crate::packs::Pack::of_plugin(id, &def, rustpg_engine::pack::read_dir_files(&dir)?).to_bytes()
}

/// The plugins of a file someone shared: a pack (each plugin it holds).
/// Each with its id, its definition and its files (relative to its folder).
pub fn from_file(bytes: &[u8]) -> Result<Vec<(String, PluginDef, Files)>> {
    let pack = crate::packs::Pack::from_bytes(bytes)?;
    if pack.plugins.is_empty() {
        bail!("{} holds no plugin", pack.manifest.title);
    }
    pack.plugins
        .into_iter()
        .map(|p| {
            let text = p.files.iter().find(|(f, _)| f == PLUGIN_FILE).map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            let def: PluginDef = ron::from_str(&text).with_context(|| format!("reading the {PLUGIN_FILE} of {}", p.id))?;
            Ok((p.id, def, p.files))
        })
        .collect()
}

/// Files with their paths relative to a folder.
pub type Files = Vec<(String, Vec<u8>)>;

/// What installing a plugin did.
#[derive(Debug, PartialEq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    /// The version it replaced (None: new).
    pub replaced: Option<String>,
}

/// Puts a plugin's files into `root/plugins/<id>` (replacing the folder) and lists it in the
/// project (keeping its order, on / off and parameter values when it was there).
pub fn install(project: &mut Project, id: &str, def: &PluginDef, files: &[(String, Vec<u8>)]) -> Result<Installed> {
    let dir = plugin_dir(&project.root, id);
    let replaced = read_def(&project.root, id).ok().map(|d| d.version);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    for (rel, b) in files {
        let p = dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        rustpg_engine::sys::write(&p, b).with_context(|| format!("writing {}", p.display()))?;
    }
    if !project.config.plugins.iter().any(|r| r.id == id) {
        project.config.plugins.push(PluginRef::new(id));
    }
    Ok(Installed { id: id.to_string(), name: def.name.clone(), version: def.version.clone(), replaced })
}

/// Installs the plugin of another folder (the asset library's `plugins/<id>`).
pub fn install_from(project: &mut Project, from_root: &Path, id: &str) -> Result<Installed> {
    let def = read_def(from_root, id)?;
    let files = rustpg_engine::pack::read_dir_files(&plugin_dir(from_root, id))?;
    install(project, id, &def, &files)
}

/// Removes a plugin: its folder and its entry.
pub fn remove(project: &mut Project, id: &str) -> Result<()> {
    let dir = plugin_dir(&project.root, id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    project.config.plugins.retain(|r| r.id != id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::hooks::HookDef;
    use rustpg_engine::plugins::{apply, write_def, ParamDef, ParamKind, ParamValue};

    #[test]
    fn a_plugin_packs_installs_and_applies() {
        let root = std::env::temp_dir().join(format!("rustpg_plugin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("src");
        let def = PluginDef {
            name: "Test".into(),
            version: "1.0".into(),
            api: "0.27".into(),
            parameters: vec![ParamDef { name: "times".into(), label: String::new(), kind: ParamKind::Number, default: Some(ParamValue::Number(2.0)), min: 0.0, max: 0.0, help: String::new() }],
            hooks: vec![HookDef { hook: "damage".into(), function: "test_times".into(), priority: 0, enabled: true }],
            ..Default::default()
        };
        write_def(&src, "test", &def).unwrap();
        std::fs::create_dir_all(plugin_dir(&src, "test").join("scripts")).unwrap();
        std::fs::write(plugin_dir(&src, "test").join("scripts/test.rhai"), "fn test_times(m) { m }").unwrap();
        std::fs::create_dir_all(plugin_dir(&src, "test").join("defs")).unwrap();
        std::fs::write(plugin_dir(&src, "test").join("defs/sounds.ron"), r#"[(id: "ding", file: "sounds/ding.wav")]"#).unwrap();
        // Shared as a pack, it comes back as it was.
        let bytes = pack(&src, "test").unwrap();
        crate::packs::check_is_pack(&bytes).unwrap();
        let [(id, back, files)]: [(String, PluginDef, Files); 1] = from_file(&bytes).unwrap().try_into().unwrap();
        // (A plugin file of 0.35 is refused with the one message.)
        let old: Vec<(String, Vec<u8>)> = files.iter().map(|(f, b)| (format!("test/{f}"), b.clone())).collect();
        let mut old = rustpg_engine::pack::write(&old).unwrap();
        old[..8].copy_from_slice(b"R2DPAK1\0");
        assert_eq!(from_file(&old).unwrap_err().to_string(), rustpg_engine::project::MADE_BEFORE_045);
        assert_eq!((id.as_str(), &back), ("test", &def));
        assert!(files.iter().any(|(p, _)| p == "scripts/test.rhai"));
        let proj_root = root.join("proj");
        std::fs::create_dir_all(&proj_root).unwrap();
        let mut project = Project { root: proj_root.clone(), config: rustpg_engine::project::ProjectConfig::new("P"), db: Default::default() };
        let i = install(&mut project, &id, &back, &files).unwrap();
        assert_eq!(i.replaced, None);
        assert_eq!(project.config.plugins, vec![PluginRef::new("test")]);
        project.config.plugins[0].parameters.insert("times".into(), ParamValue::Number(3.0));
        let applied = apply(&mut project);
        assert!(applied.warnings.is_empty(), "{:?}", applied.warnings);
        assert_eq!(applied.ids, ["test"]);
        assert_eq!(applied.params["test"]["times"], ParamValue::Number(3.0));
        assert_eq!(project.config.hooks.len(), 1);
        assert_eq!(project.db.sound("ding").map(|s| s.file.as_str()), Some("plugins/test/sounds/ding.wav"));
        // A newer version replaces it; the project's settings stay.
        let newer = PluginDef { version: "1.1".into(), ..def.clone() };
        let i = install(&mut project, "test", &newer, &files).unwrap();
        assert_eq!(i.replaced.as_deref(), Some("1.0"));
        assert_eq!(project.config.plugins.len(), 1);
        // Too new for this engine: left out.
        write_def(&proj_root, "test", &PluginDef { api: "99.0".into(), ..def }).unwrap();
        let mut again = Project { root: proj_root.clone(), config: project.config.clone(), db: Default::default() };
        let applied = apply(&mut again);
        assert!(applied.ids.is_empty() && !applied.warnings.is_empty());
        remove(&mut project, "test").unwrap();
        assert!(project.config.plugins.is_empty() && !plugin_dir(&proj_root, "test").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
