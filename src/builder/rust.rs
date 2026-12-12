//! This file handles the generation of all Rust-specific source code
//! for flowlang commands.

use std::collections::HashSet;
use std::fs::{create_dir_all, read_to_string};
use std::path::Path;

use ndata::dataarray::DataArray;
use ndata::dataobject::DataObject;

use crate::DataStore;

use super::util::{update_mod_file_content, lookup_rust_api_data_type};

/// Orchestrates the generation of a single Rust command's source file.
///
/// It generates the source code from metadata and writes it to a file if it has changed.
/// It then updates the relevant `mod.rs` files to include this new command module.
/// Returns true if a file was written, indicating a change.
pub(crate) fn build_rust_command(
    output_path: &Path,
    lib_name: &str,
    control_name: &str,
    command_name: &str,
    store: &DataStore,
) -> bool {
    let mut artifact_changed = false;
    let command_id = store.lookup_cmd_id(lib_name, control_name, command_name);

    if !store.exists(lib_name, &command_id) {
        println!("Command ID {} not found for {}:{}:{}", command_id, lib_name, control_name, command_name);
        return false;
    }

    let command_metadata = store.get_data(lib_name, &command_id);
    let data_section = command_metadata.get_object("data");
    let rust_file_id = data_section.get_string("rust");

    let mut rust_meta = store.get_data(lib_name, &rust_file_id);
    let source_file_path = store.get_data_file(lib_name, &(rust_file_id.clone() + ".rs"));
    let source_code = store.read_file(source_file_path);

    // Inject context into the metadata before generation
    rust_meta.put_string("lib", lib_name);
    rust_meta.put_string("ctl", control_name);
    rust_meta.put_string("cmd", command_name);
    rust_meta.put_string("flowlang_path", flowlang_path_for(lib_name, store));

    let command_and_control_output_path = output_path.join(lib_name).join(control_name);

    if build_rust_command_source(&command_and_control_output_path, rust_meta, &source_code) {
        artifact_changed = true;
    }

    // After generating the source, update the module tree. Wiring counts as
    // a change: a NEW command's generated file can be byte-identical to a
    // stale one on disk, leaving the added `cmds.push` line as the only
    // difference — and an unchanged verdict would skip the cargo build (and
    // the FFI hot-reload) even though the crate does not yet register it.
    if build_mod_files_for_rust_command(
        &command_and_control_output_path,
        control_name,
        command_name,
        &rust_file_id,
    ) {
        artifact_changed = true;
    }

    artifact_changed
}

/// How generated code names the flowlang crate. `::flowlang` everywhere (the leading `::` can
/// only mean the crate, even beside a library module named `flowlang`), except for a library
/// built into the flowlang crate itself (root "." in the flowlang checkout), where it is `crate`.
fn flowlang_path_for(lib_name: &str, store: &DataStore) -> &'static str {
    let (root, _) = super::util::get_crate_info(&store.lib_info(lib_name));
    if root != "." { return "::flowlang"; }
    let manifest = read_to_string(super::util::get_project_top_level_path().join("Cargo.toml")).unwrap_or_default();
    let own = manifest.lines().any(|l| l.replace(' ', "") == "name=\"flowlang\"");
    if own { "crate" } else { "::flowlang" }
}

/// Generates and writes the Rust source file for a command.
/// Returns true if the file was written (i.e., content was new or changed).
fn build_rust_command_source(
    output_path: &Path,
    meta: DataObject,
    template_code: &str,
) -> bool {
    let command_name = meta.get_string("cmd");
    let generated_src = generate_rust_source_from_meta(meta, template_code);
    let rust_output_file = output_path.join(format!("{}.rs", command_name));

    // Only write the file if it doesn't exist or the content has changed.
    let mut needs_write = true;
    if rust_output_file.exists() {
        if let Ok(old_src) = read_to_string(&rust_output_file) {
            if old_src == generated_src {
                needs_write = false;
            }
        }
    }

    if needs_write {
        create_dir_all(output_path).expect("Failed to create directory for rust command source");
        std::fs::write(&rust_output_file, generated_src)
            .expect(&format!("Unable to write Rust file: {:?}", rust_output_file));
        return true;
    }
    false
}

/// Updates the `mod.rs` files at the control and library level to include the new command.
/// Returns whether any mod file changed.
fn build_mod_files_for_rust_command(
    command_output_path: &Path,
    control_name: &str,
    command_name: &str,
    rust_cmd_meta_id: &str,
) -> bool {
    let mut modified = false;

    // Update the control's mod.rs (e.g., src/my_lib/my_control/mod.rs)
    let ctl_mod_file = command_output_path.join("mod.rs");
    // It's assumed ensure_mod_file_has_cmdinit was already called during scaffolding.
    modified |= update_mod_file_content(&ctl_mod_file, &format!("pub mod {};", command_name), None);
    modified |= update_mod_file_content(&ctl_mod_file, &format!("cmds.push((\"{}\".to_string(), {}::execute, \"\".to_string()));", rust_cmd_meta_id, command_name), None);

    // Update the library's mod.rs (e.g., src/my_lib/mod.rs)
    let lib_mod_path = command_output_path.parent()
        .expect("Command output path should have a parent (library module level)");
    let lib_mod_file = lib_mod_path.join("mod.rs");
    modified |= update_mod_file_content(&lib_mod_file, &format!("pub mod {};", control_name), None);
    modified |= update_mod_file_content(&lib_mod_file, &format!("{}::cmdinit(cmds);", control_name), None);

    modified
}

/// Generates the full Rust source code string for a command from its metadata and user code.
fn generate_rust_source_from_meta(meta: DataObject, user_code: &str) -> String {
    let data_section = meta.get_object("data");
    let command_name = meta.get_string("cmd");
    let user_provided_imports = data_section.get_string("import");
    let returntype_meta_str = data_section.get_string("returntype");
    let params_array = data_section.get_array("params");

    let mut src = String::new();

    // Ensure required ndata imports are present
    let dataobject_import = "use ndata::dataobject::DataObject;";
    if !user_provided_imports.contains(dataobject_import) {
        src.push_str(dataobject_import);
        src.push('\n');
    }

    let mut wrapper_ndata_types_needed = HashSet::new();
    for param_value in params_array.objects() {
        let param_obj = param_value.object();
        let meta_type = param_obj.get_string("type");
        let rust_type = lookup_rust_api_data_type(&meta_type);
        if ["DataArray", "DataBytes", "Data"].contains(&rust_type) {
            wrapper_ndata_types_needed.insert(rust_type.to_string());
        }
    }
    let rust_return_type = lookup_rust_api_data_type(&returntype_meta_str);
    if ["DataArray", "DataBytes", "Data"].contains(&rust_return_type) {
        wrapper_ndata_types_needed.insert(rust_return_type.to_string());
    }
    let rust_return_type = rust_return_type.to_string();

    let ndata_types_to_import = [
        ("DataArray", "ndata::dataarray"),
        ("DataBytes", "ndata::databytes"),
        ("Data", "ndata::data"),
    ];

    for (type_name_str, module_path_str) in ndata_types_to_import.iter() {
        if wrapper_ndata_types_needed.contains(*type_name_str) {
            let use_line = format!("use {}::{};", module_path_str, type_name_str);
            if !user_provided_imports.contains(&use_line) {
                 src.push_str(&use_line);
                 src.push('\n');
            }
        }
    }

    src.push_str(&user_provided_imports);
    src.push('\n');

    // Generate the `execute` wrapper function. Everything that used to be spelled out here -
    // the parameter presence check, the catch_unwind, the panic message, packing the return
    // value under `a` - lives in `flowlang::rustcmd::guard`. guard is generic, so it is
    // compiled into THIS crate: in a hot-loaded dylib the catch still happens inside the
    // dylib, and no panic unwinds across the FFI boundary ("Rust cannot catch foreign
    // exceptions, aborting"). Extraction runs inside the guard's closure, so a missing
    // parameter or a wrong TYPE (get_int on a string, say) is a failure result, not an abort.
    let (param_extraction_code, function_call_args, user_fn_param_defs) =
        generate_rust_invoke_parts(params_array.clone());
    let flowlang_path = if meta.has("flowlang_path") { meta.get_string("flowlang_path") } else { "::flowlang".to_string() };
    let names: Vec<String> = params_array
        .objects()
        .iter()
        .map(|p| format!("\"{}\"", p.object().get_string("name")))
        .collect();
    src.push_str("pub fn execute(o: DataObject) -> DataObject {\n");
    src.push_str(&format!("    {}::rustcmd::guard(&o, &[{}], || {{\n", flowlang_path, names.join(", ")));
    for line in param_extraction_code.lines() {
        src.push_str("    ");
        src.push_str(line);
        src.push('\n');
    }
    src.push_str(&format!("        {}({})\n", command_name, function_call_args));
    src.push_str("    })\n}\n\n");

    // Append the user's actual function code
    src.push_str(&format!("pub fn {}({}) -> {} {{\n", command_name, user_fn_param_defs, rust_return_type));
    src.push_str(user_code);
    src.push_str("\n}\n");
    src
}

/// Generates the code snippets for parameter handling in the `execute` wrapper.
fn generate_rust_invoke_parts(params: DataArray) -> (String, String, String) {
    let mut param_extraction_code = String::new();
    let mut function_call_args = String::new();
    let mut user_fn_param_defs = String::new();

    for (index, param_value) in params.objects().iter().enumerate() {
        let param_obj = param_value.object();
        let name = param_obj.get_string("name");
        let meta_type = param_obj.get_string("type");
        let rust_type = lookup_rust_api_data_type(&meta_type);
        let arg_var_name = format!("arg_{}", index);

        let getter_suffix = match rust_type {
            "DataObject" => "object", "DataArray" => "array", "DataBytes" => "bytes",
            "Data" => "property", "bool" => "boolean", "i64" => "int",
            "f64" => "float", "String" => "string", _ => "property",
        };
        param_extraction_code.push_str(&format!(
            "    let {}: {} = o.get_{}(\"{}\");\n", arg_var_name, rust_type, getter_suffix, name));

        if index > 0 {
            function_call_args.push_str(", ");
            user_fn_param_defs.push_str(", ");
        }
        function_call_args.push_str(&arg_var_name);
        user_fn_param_defs.push_str(&format!("{}: {}", name, rust_type));
    }
    (param_extraction_code, function_call_args, user_fn_param_defs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndata::dataarray::DataArray;

    /// A command wrapper must never be able to abort the process. Params are
    /// validated before use and extracted inside the panic guard, because this
    /// code is compiled into a hot-loaded dylib: a panic escaping it crosses an
    /// FFI boundary, where Rust aborts rather than unwinding.
    #[test]
    fn generated_wrapper_guards_its_params() {
        crate::builder::test_init();
        let mut params = DataArray::new();
        for n in ["lib", "ctl", "name", "author"] {
            let mut p = DataObject::new();
            p.put_string("name", n);
            p.put_string("type", "String");
            params.push_object(p);
        }
        let mut data = DataObject::new();
        data.put_string("import", "");
        data.put_string("returntype", "String");
        data.put_array("params", params);
        let mut meta = DataObject::new();
        meta.put_string("cmd", "remove_timer");
        meta.put_object("data", data);

        let src = generate_rust_source_from_meta(meta, "String::new()");

        // every declared param is handed to the guard for its presence check
        assert!(src.contains("::flowlang::rustcmd::guard(&o, &[\"lib\", \"ctl\", \"name\", \"author\"], || {"),
                "no guard call emitted:\n{}", src);

        // and nothing is READ before the guard opens
        let guard = src.find("rustcmd::guard").expect("no guard emitted");
        let first_get = src.find("o.get_string(\"lib\")").expect("no extraction emitted");
        assert!(first_get > guard,
                "params are extracted BEFORE the panic guard - a missing key \
                 would abort the process:\n{}", src);
        // the wrapper no longer spells out the catch or the packaging itself
        assert!(!src.contains("catch_unwind") && !src.contains("result_obj"),
                "wrapper boilerplate is back:\n{}", src);
    }
}
