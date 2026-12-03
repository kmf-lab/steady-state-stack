#![no_main]
#![allow(dead_code)]

//! Coverage-guided fuzz of the cargo-steady-state DOT reader.
//!
//! The target reads the input as a DOT file, the same way the generator does, then
//! extracts the project model. A parse error or an extract error is a correct refusal.
//! A panic is a defect.

#[path = "../../src/templates.rs"]
mod templates;
#[path = "../../src/dot_input.rs"]
mod dot_input;

#[path = "../../src/extract_details.rs"]
mod extract_details;

use dot_parser::{ast, canonical};
use libfuzzer_sys::fuzz_target;
use std::io::Write;
use std::sync::OnceLock;
use templates::ProjectModel;

fn dot_path() -> &'static std::path::Path {
    static PATH: OnceLock<std::path::PathBuf> = OnceLock::new();
    PATH.get_or_init(|| std::env::temp_dir().join(format!("ss-fuzz-dot-{}.dot", std::process::id())))
}

fuzz_target!(|data: &[u8]| {
    let slice = if data.len() > 4096 { &data[..4096] } else { data };
    let path = dot_path();
    let mut file = std::fs::File::create(path).expect("create fuzz DOT file");
    file.write_all(slice).expect("write fuzz DOT file");
    drop(file);
    if dot_input::reject_if_too_deep(&String::from_utf8_lossy(slice)).is_err() {
        return;
    }
    let Ok(ast) = ast::Graph::from_file(path) else {
        return;
    };
    if let Ok(model) = extract_details::extract_project_model("fuzz", canonical::Graph::from(ast)) {
        let model: ProjectModel = model;
        assert_eq!(model.name, "fuzz", "the model keeps the project name");
        for actor in &model.actors {
            assert_eq!(actor.formal_name().starts_with(&actor.display_name), true, "the formal name extends the display name");
        }
    }
});
