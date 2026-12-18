//! This file will contain the logic for the `rebuild_rust_api` function,
//! which generates a typed Rust API for all registered commands.
//!
//! The generated file is a module tree of stateless functions
//! (`api::gudrun::admin::list_jobs(...)`). The struct facade
//! (`api::new().gudrun.admin.list_jobs(...)`, and the `API` static built from it)
//! was deprecated in favour of the module tree and is no longer generated
//! (flowlang 0.3.52): call `crate::api::<lib>::<ctl>::<cmd>(...)`.
//!
//! A generated function runs its command through `RustCmd::call`: when the
//! callee fails (a panic, a missing parameter), the function panics with the
//! callee's own message, which the calling command's wrapper catches - so the
//! message reaches the outermost caller unchanged instead of being returned as
//! a value or lost in a type mismatch.
//!
//! Every reference to a dependency crate in generated code is `::`-anchored
//! (`::flowlang::rustcmd::RustCmd`, `use ::ndata::...`). This is load-bearing:
//! a library named `flowlang` exists in most stores, so the generated
//! `pub mod flowlang` (previously `pub struct flowlang`) shadows the bare
//! crate path — a glob import of the module form resolves `flowlang::rustcmd` into the generated module (E0433).
//! A leading `::` can only mean the crate.

use std::collections::{BTreeSet, HashMap};
use std::fs::{create_dir_all, read_dir};

use crate::DataStore;

use super::util::{get_crate_info, get_project_top_level_path, lookup_rust_api_data_type, lookup_rust_api_ndata_method_suffix};

/// One rust command's metadata, resolved from the store.
struct ApiCommand {
    name: String,
    impl_id: String,
    /// (name, rust type, ndata method suffix) per declared param
    params: Vec<(String, String, String)>,
    return_rust_type: String,
    return_suffix: String,
}

/// Scans all libraries and commands to generate a typed Rust API, writing
/// `src/api.rs` into every sub-crate (libraries whose root is not ".").
///
/// Each crate gets its OWN file: the libraries rooted in that crate plus the
/// libraries they declare in their meta.json `uses` list (see
/// [`crate_api_libs`]). A crate holding a library with no `uses` field gets
/// every library, as before. A file whose content did not change is not
/// rewritten, so cargo does not rebuild the crate for it.
pub(crate) fn rebuild_rust_api() {
    let store = DataStore::new();
    let project_top_level_path = get_project_top_level_path();

    let mut crates = BTreeSet::new();
    let mut libs: Vec<LibUses> = Vec::new();
    let mut lib_names = Vec::new();
    let lib_entries = read_dir("data")
        .expect("Failed to read 'data' directory for API rebuilding.");
    for dir_entry_result in lib_entries {
        let dir_entry = dir_entry_result.expect("Error reading a directory entry in 'data'.");
        let lib_name = dir_entry.file_name().into_string().expect("Library name is not valid UTF-8.");
        let lib_metadata = store.lib_info(&lib_name);
        let (root_name, _) = get_crate_info(&lib_metadata);
        if root_name != "." {
            crates.insert(root_name.clone());
        }
        libs.push((lib_name.clone(), root_name, declared_uses(&lib_metadata)));
        if store.exists(&lib_name, "controls") {
            lib_names.push(lib_name);
        }
    }
    // read_dir order is filesystem-dependent; sort so the output is stable.
    lib_names.sort();

    // One generated module per library, built on first use and shared by
    // every crate that includes it.
    let mut modules: HashMap<String, String> = HashMap::new();

    for crate_name in crates {
        for (lib, root, uses) in &libs {
            if root != &crate_name { continue; }
            for used in uses.iter().flatten() {
                if used != "*" && !lib_names.contains(used) {
                    eprintln!("WARNING: library {} uses {}, which is not installed - it is left out of {}/src/api.rs",
                              lib, used, crate_name);
                }
            }
        }
        let mut code = HEADER.to_string();
        for lib_name in crate_api_libs(&crate_name, &libs, &lib_names) {
            let module = modules.entry(lib_name.clone())
                .or_insert_with(|| generate_lib_module(&store, &lib_name));
            code.push_str(module);
        }

        let api_file_path = project_top_level_path.join(&crate_name).join("src").join("api.rs");
        if std::fs::read_to_string(&api_file_path).map(|old| old == code).unwrap_or(false) {
            continue;
        }
        if let Some(parent_dir) = api_file_path.parent() {
            create_dir_all(parent_dir).expect(&format!("Failed to create directory for api.rs: {:?}", parent_dir));
        }
        std::fs::write(&api_file_path, &code)
            .expect(&format!("Unable to write API file to {:?}", api_file_path));
    }
}

/// (library, crate root, declared `uses`) - one per library in the store.
type LibUses = (String, String, Option<Vec<String>>);

/// A library's `uses` list from its meta.json: the OTHER libraries whose
/// commands its Rust code calls through `crate::api`. `None` when the field
/// is absent or not an array - the library has not declared anything.
fn declared_uses(meta: &crate::DataObject) -> Option<Vec<String>> {
    if !meta.has("uses") || !meta.get_property("uses").is_array() {
        return None;
    }
    let mut uses = Vec::new();
    for v in meta.get_array("uses").objects() {
        if v.is_string() {
            let name = v.string().trim().to_string();
            if !name.is_empty() { uses.push(name); }
        }
    }
    Some(uses)
}

/// Which libraries one crate's `api.rs` covers, in sorted order.
///
/// The libraries rooted in the crate, plus every library they name in `uses`.
/// Only direct uses: a generated function dispatches by command id at run
/// time, so it needs nothing from the callee's own dependencies. When any
/// library in the crate has no `uses` list, or lists `*`, the crate gets
/// every available library - what every crate got before `uses` existed, and
/// what a scratch crate that may call anything wants. A used library that is
/// not in `available` is left out.
pub fn crate_api_libs(crate_name: &str, libs: &[LibUses], available: &[String]) -> Vec<String> {
    let mut wanted = BTreeSet::new();
    for (lib, root, uses) in libs {
        if root != crate_name { continue; }
        match uses {
            None => return available.to_vec(),
            Some(list) => {
                if list.iter().any(|u| u == "*") { return available.to_vec(); }
                wanted.insert(lib.clone());
                wanted.extend(list.iter().cloned());
            }
        }
    }
    available.iter().filter(|l| wanted.contains(*l)).cloned().collect()
}

/// Builds the complete `api.rs` source for the given libraries.
///
/// Public so an external harness can generate against any store and compile
/// the result; `rebuild_rust_api` is this plus the write-to-sub-crates loop.
pub fn generate_api_code(store: &DataStore, lib_names: &[String]) -> String {
    let mut code = HEADER.to_string();
    for lib_name in lib_names {
        code.push_str(&generate_lib_module(store, lib_name));
    }
    code
}

/// Builds one library's `pub mod <lib> { ... }` block.
fn generate_lib_module(store: &DataStore, lib_name: &str) -> String {
    let mut modules = String::new();
    {
        let safe_lib = lib_name.replace("-", "_");
        modules.push_str(&format!("pub mod {} {{\n", safe_lib));

        let controls_data = store.get_data(lib_name, "controls");
        let list = controls_data.get_object("data").get_array("list");

        for control_val in list.objects() {
            let control = control_val.object();
            let ctl_name = control.get_string("name");
            let safe_ctl = ctl_name.replace("-", "_");
            let ctl_id = control.get_string("id");
            if !store.exists(lib_name, &ctl_id) {
                continue;
            }

            // A record store.get_data cannot parse (e.g. ndata 0.3.16's json
            // parser rejects every negative number — a scene facet with
            // "x":-2.4 makes its whole control record unreadable) must not
            // abort the API build for every other library: skip the control,
            // say so, and keep going. Its commands are absent from the API
            // until the record parses again.
            let commands = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || collect_rust_commands(store, lib_name, &ctl_id)))
                .unwrap_or_else(|_| {
                    eprintln!("WARNING: skipping API for {}:{} — a record in its chain does not parse",
                              lib_name, ctl_name);
                    Vec::new()
                });

            // ---- module half ----
            modules.push_str(&format!("    pub mod {} {{\n", safe_ctl));
            modules.push_str("        use ::ndata::dataobject::DataObject;\n");
            modules.push_str("        use ::ndata::dataarray::DataArray;\n");
            modules.push_str("        use ::ndata::databytes::DataBytes;\n");
            modules.push_str("        use ::ndata::data::Data;\n\n");
            for cmd in &commands {
                let params_sig = cmd.params.iter()
                    .map(|(n, t, _)| format!("{}: {}", n, t))
                    .collect::<Vec<_>>()
                    .join(", ");
                modules.push_str(&format!("        pub fn {}({}) -> {} {{\n",
                    cmd.name, params_sig, cmd.return_rust_type));
                let d_mut = if cmd.params.is_empty() { "" } else { "mut " };
                modules.push_str(&format!("            let {}d = DataObject::new();\n", d_mut));
                for (pname, ptype, psuffix) in &cmd.params {
                    let amp = if ptype == "String" { "&" } else { "" };
                    let method_prefix = if psuffix == "property" { "set" } else { "put" };
                    modules.push_str(&format!("            d.{}_{}(\"{}\", {}{});\n",
                        method_prefix, psuffix, pname, amp, pname));
                }
                modules.push_str(&format!(
                    "            ::flowlang::rustcmd::RustCmd::call(\"{}\", d).get_{}(\"a\")\n        }}\n\n",
                    cmd.impl_id, cmd.return_suffix));
            }
            modules.push_str("    }\n");

        }

        modules.push_str("}\n\n");
    }
    modules
}

const HEADER: &str = r#"#![allow(non_camel_case_types, unused_variables, unused_imports, dead_code)]
pub use ::ndata::dataobject::DataObject;
pub use ::ndata::dataarray::DataArray;
pub use ::ndata::databytes::DataBytes;
pub use ::ndata::data::Data;

"#;

/// Resolves a control's rust-typed commands to their signatures.
fn collect_rust_commands(store: &DataStore, lib_name: &str, ctl_id: &str) -> Vec<ApiCommand> {
    let mut commands = Vec::new();
    let ctldata = store.get_data(lib_name, ctl_id);
    let d = ctldata.get_object("data");
    if !d.has("cmd") {
        return commands;
    }
    for command_val in d.get_array("cmd").objects() {
        let command = command_val.object();
        let cmd_id = command.get_string("id");
        if !store.exists(lib_name, &cmd_id) {
            continue;
        }
        let cmd_data = store.get_data(lib_name, &cmd_id).get_object("data");
        if !cmd_data.has("type") || cmd_data.get_string("type") != "rust" {
            continue;
        }
        let impl_id = cmd_data.get_string("rust");
        let impl_data = store.get_data(lib_name, &impl_id).get_object("data");
        let rtype = impl_data.get_string("returntype");
        let mut params = Vec::new();
        for param_val in impl_data.get_array("params").objects() {
            let param = param_val.object();
            let ptype = param.get_string("type");
            params.push((
                param.get_string("name"),
                lookup_rust_api_data_type(&ptype).to_string(),
                lookup_rust_api_ndata_method_suffix(&ptype).to_string(),
            ));
        }
        commands.push(ApiCommand {
            name: command.get_string("name").replace("-", "_"),
            impl_id,
            params,
            return_rust_type: lookup_rust_api_data_type(&rtype).to_string(),
            return_suffix: lookup_rust_api_ndata_method_suffix(&rtype).to_string(),
        });
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generated_for_this_repo() -> String {
        crate::builder::test_init();
        let store = DataStore::new();
        // this repo's store contains a library literally named "flowlang" —
        // the shadowing case that broke the struct-based generator (E0223)
        let libs = vec!["flowlang".to_string(), "mcp".to_string(), "testflow".to_string()];
        generate_api_code(&store, &libs)
    }

    #[test]
    fn api_output_is_a_module_tree_with_anchored_paths() {
        let src = generated_for_this_repo();

        assert!(src.contains("pub mod flowlang {"), "module tree missing");
        // the struct facade is gone
        assert!(!src.contains("pub struct") && !src.contains("pub const fn new()") && !src.contains("old_"),
                "the deprecated facade is still generated");
        // a callee's failure re-panics with its message instead of an opaque expect
        assert!(src.contains("::flowlang::rustcmd::RustCmd::call("), "functions do not go through RustCmd::call");
        assert!(!src.contains(".expect("), "an expect would replace the callee's message");

        // every dependency-crate path is ::-anchored; a bare `flowlang::` or
        // `ndata::` path resolves into the generated items instead (E0223/E0433)
        for needle in ["flowlang::rustcmd::RustCmd", "ndata::dataobject::DataObject",
                       "ndata::dataarray::DataArray", "ndata::databytes::DataBytes",
                       "ndata::data::Data"] {
            for (i, _) in src.match_indices(needle) {
                assert!(i >= 2 && &src[i - 2..i] == "::",
                        "un-anchored crate path at byte {}: ...{}", i,
                        &src[i.saturating_sub(20)..(i + needle.len()).min(src.len())]);
            }
        }
        assert!(!src.contains("use super::super::*"),
                "glob import would pull generated modules over the extern crates");

        // a known command appears as a plain function with its real signature
        assert!(src.contains("pub fn hex_encode(a: String) -> String {"));
    }

    #[test]
    fn a_crate_api_covers_its_own_libraries_and_what_they_use() {
        let s = |x: &str| x.to_string();
        let uses = |v: &[&str]| Some(v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let libs: Vec<LibUses> = vec![
            (s("app"), s("core"), uses(&[])),
            (s("dev"), s("core"), uses(&["app"])),
            (s("shop"), s("shop"), uses(&["dev", "missing"])),
            (s("old"), s("old"), None),
            (s("pad"), s("pad"), uses(&["*"])),
            (s("half"), s("mixed"), uses(&[])),
            (s("other"), s("mixed"), None),
            (s("nocode"), s("core"), uses(&[])),
        ];
        // "nocode" has no controls index, so it is not available
        let available: Vec<String> = ["app", "dev", "half", "old", "other", "pad", "shop"]
            .iter().map(|x| x.to_string()).collect();

        assert_eq!(crate_api_libs("core", &libs, &available), vec!["app", "dev"]);
        // own library + direct uses only (dev's use of app does not carry over);
        // a used library that is not installed is left out
        assert_eq!(crate_api_libs("shop", &libs, &available), vec!["dev", "shop"]);
        // no uses list, a `*`, or one undeclared library in the crate = everything
        assert_eq!(crate_api_libs("old", &libs, &available), available);
        assert_eq!(crate_api_libs("pad", &libs, &available), available);
        assert_eq!(crate_api_libs("mixed", &libs, &available), available);
        // a crate no library is rooted in gets nothing
        assert!(crate_api_libs("nobody", &libs, &available).is_empty());
    }

    #[test]
    fn uses_is_read_from_meta_json() {
        crate::builder::test_init();
        let meta = |t: &str| crate::DataObject::from_string(t);
        assert_eq!(declared_uses(&meta("{}")), None);
        assert_eq!(declared_uses(&meta(r#"{"uses":"app"}"#)), None);
        assert_eq!(declared_uses(&meta(r#"{"uses":[]}"#)), Some(vec![]));
        assert_eq!(declared_uses(&meta(r#"{"uses":["app"," dev ","",3]}"#)),
                   Some(vec!["app".to_string(), "dev".to_string()]));
    }

    #[test]
    #[ignore = "writes a temp crate depending on this checkout and cargo-checks the generated API; run with -- --ignored"]
    fn api_output_compiles() {
        let src = generated_for_this_repo();
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let dir = std::env::temp_dir().join("flowlang-apicheck");
        let src_dir = dir.join("src");
        create_dir_all(&src_dir).unwrap();
        std::fs::write(dir.join("Cargo.toml"), format!(
            "[package]\nname = \"apicheck\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nflowlang = {{ path = \"{}\" }}\nndata = \"0.3.16\"\n\
             [workspace]\n", manifest_dir)).unwrap();
        std::fs::write(src_dir.join("lib.rs"), "pub mod api;\n").unwrap();
        std::fs::write(src_dir.join("api.rs"), &src).unwrap();

        let out = std::process::Command::new("cargo")
            .arg("check")
            .current_dir(&dir)
            .env("CARGO_TARGET_DIR", dir.join("target"))
            .output()
            .expect("failed to run cargo");
        assert!(out.status.success(),
                "generated api.rs does not compile:\n{}",
                String::from_utf8_lossy(&out.stderr));
    }
}
