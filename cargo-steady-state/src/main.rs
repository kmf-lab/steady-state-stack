//! # cargo-steady-state - A tool to generate Rust code from a DOT file
//! Dot files can be written by hand or with the help of LLMs. This generates a new empty project.

// ss[related tooling.cargo-driver-strings]
mod extract_details;
mod args;
mod templates;

// ss[related tooling.cargo-driver-strings]
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
// ss[related tooling.cargo-driver-strings]
use std::str::FromStr;
use askama::Template;
use dot_parser::{ast, canonical};
// ss[related tooling.cargo-driver-strings]
use flexi_logger::{Logger, LogSpecBuilder};
#[allow(unused_imports)]
use log::*;
// ss[related tooling.cargo-driver-strings]
use clap::*;
use crate::args::Args;
use crate::templates::*;

#[derive(Default)]
// ss[related tooling.cargo-driver-strings]
struct ProjectModel {
    pub(crate) name: String,
    pub(crate) actors: Vec<Actor>,
    pub(crate) channels: Vec<Vec<Channel>>,
}

//TODO: code gen organize by flow. take actors and create them from inputs down to outputs???

// ss[related tooling.cargo-driver-strings]
fn main() {
    let opt = Args::parse();

    if let Ok(s) = LevelFilter::from_str(&opt.loglevel) {
        let mut builder = LogSpecBuilder::new();
        builder.default(s); // Set the default level
        let log_spec = builder.build();

        Logger::with(log_spec)
            .format(flexi_logger::colored_with_thread)
            .start().expect("Logger did not start");
    } else {
        eprint!("Warning: Logger initialization failed with bad level: {:?}. There will be no logging.", &opt.loglevel);
    }
    process_dot_file(&opt.dotfile, &opt.name);
}

// ss[related tooling.cargo-driver-strings]
fn process_dot_file(dotfile: &str, name: &str) {
    match ast::Graph::from_file(dotfile) {
        Ok(ast) => {
            //Dot is clean now try to build the folders
            ///////////
            ///////////
            // Create the project directory
            let mut working_path = PathBuf::from(name);
            if let Err(e) = fs::create_dir_all(&working_path) {
                error!("Failed to create project directory: {}", e);
                return;
            }
            let base_folder_path = working_path.clone();

            // Construct the source folder path
            working_path.push("src");
            if let Err(e) = fs::create_dir_all(&working_path) {
                error!("Failed to create source directory: {}", e);
                return;
            }
            // Save the source folder path for later use
            let source_folder_path = working_path.clone();

            // Construct the actor folder path
            working_path.push("actor");
            if let Err(e) = fs::create_dir_all(&working_path) {
                error!("Failed to create actor directory: {}", e);
                return;
            }
            // Save the actor folder path for later use
            let actor_folder_path = working_path.clone();

            trace!("Project folder created at: {}", base_folder_path.display());
            trace!("Source folder created at: {}", source_folder_path.display());
            trace!("Actor folder created at: {}", actor_folder_path.display());

            ///////////
            ///////////
            //folders done now extract the project details
            ///////////
            match extract_details::extract_project_model(name, canonical::Graph::from(ast)) {
                Ok(project_model) => {
                    trace!("Project model extracted");
                    //last write out the project files
                    if let Err(e) = write_project_files(project_model, &base_folder_path, &source_folder_path, &actor_folder_path) {
                        error!("Partial project files written: {}", e);
                    }
                    println!("New project written to: {}", base_folder_path.display());
                    println!("Check it (expect TODO and unused warnings): cd {} && cargo build", base_folder_path.display());
                }
                Err(e) => {
                     error!("Failed to extract project model: {}", e);
                }
            }
        }
        Err(e) => {
            error!("Failed to parse dot file: {}", e);
        }
    }

}

// ss[related tooling.cargo-driver-strings]
fn write_project_files(pm: ProjectModel
                       , folder_base: &Path
                       , folder_src: &Path
                       , folder_actor: &Path) -> Result<(), Box<dyn Error>> {

   let cargo = folder_base.join("Cargo.toml");
   fs::write(cargo, templates::CargoTemplate { name: &pm.name }.render()?)?;

    let docker = folder_base.join("Dockerfile");
    fs::write(docker, templates::DockerFileTemplate { name: &pm.name }.render()?)?;

   let gitignore = folder_base.join(".gitignore");
   fs::write(gitignore, templates::GitIgnoreTemplate {}.render()?)?;

   let args_rs = folder_src.join("args.rs");
   fs::write(args_rs, templates::ArgsTemplate {}.render()?)?;

   let main_rs = folder_src.join("main.rs");
   let mut actor_mods:Vec<String> =  pm.actors.iter().map(|f| f.mod_name.clone()).collect();
   actor_mods.sort();
   actor_mods.dedup();

   fs::write(main_rs, templates::MainTemplate {
       note_for_the_user: format!("//TO{}: ","DO"), //do not change, this is not for you
       project_name: pm.name.clone(),        
        actor_mods,
        channels: &pm.channels,
        actors: &pm.actors,
   }.render()?)?;

   for actor in pm.actors {
       let actor_file_rs = folder_actor.join(Path::new(&actor.mod_name)).with_extension("rs");

       //need list of unique message types, do we dedup here??
       let mut my_struct_use:Vec<String> = actor.rx_channels
            .iter()
            .filter(|f| !f[0].from_mod.eq(&f[0].to_mod))//if to and from same place then its not use it will be define later
            .map(|f| format!("use crate::actor::{}::{}",if f[0].from_mod.is_empty() { "UNKNOWN" } else {&f[0].from_mod}, f[0].message_type))
            .collect();

       //NOTE: if we use a struct of the same name we assume it is the same and
       //      do not define it again. if its bundled only define it for the first
       let mut my_struct_def:Vec<String> = actor.tx_channels
           .iter()
           .filter(|f| {
               if !f[0].bundle_struct_mod.is_empty() && !actor.mod_name.eq(&f[0].bundle_struct_mod) &&
                  !f[0].is_unbundled {
                   my_struct_use.push(format!("use crate::actor::{}::{}",
                                              &f[0].bundle_struct_mod,
                                              f[0].message_type));
                   false
               } else {
                   true
               }
              } )
           .filter(|f| actor.rx_channels.iter().all(|g| {
                       //if we have no rx on this actor returns true, nothing to check
                       //if ALL the actor rx to not equal this actor tx type
                       !g[0].message_type.eq(&f[0].message_type)
                       //unless channel is coming from the same place, ie a loopback
                          || g[0].from_mod.eq(&f[0].from_mod)
                    }
           ))
           .map(|f| format!("{}pub(crate) struct {}", derive_block(f[0].copy), f[0].message_type))
           .collect();
       ///////////////////////////
       my_struct_use.sort();
       my_struct_use.dedup();
       my_struct_def.sort();
       my_struct_def.dedup();


       let full_driver_block = build_driver_block(&actor);
     
       //build monitor lists
       let rx_monitor_defs = monitor_defs("rx",&actor.rx_channels);
       let tx_monitor_defs = monitor_defs("tx",&actor.tx_channels);

       fs::write(actor_file_rs, templates::ActorTemplate {
               is_on_graph_edge: actor.is_on_graph_edge(),
               note_for_the_user: format!("//TO{}: ","DO"), //do not change, this is not for you
               //this is for me as an actor so the name does not require suffix
               display_name: actor.display_name,
               has_bundles: actor.rx_channels.iter().any(|f| f.len()>1) || actor.tx_channels.iter().any(|f| f.len()>1),
               rx_channels: actor.rx_channels,
               tx_channels: actor.tx_channels,
               rx_monitor_defs,
               tx_monitor_defs,
               full_driver_block,
               message_types_to_use: my_struct_use,
               message_types_to_define: my_struct_def,
       }.render()?)?;
   }
   Ok(())
}


// ss[impl tooling.cargo-driver-strings]
// ss[impl tooling.cargo-bundle-codegen]
// ss[impl tooling.cargo-capacity-driven]
// ss[impl tooling.cargo-index-wait]
/// Plan for emitting a wait on one OnEvent / OnCapacity channel part.
enum BundleWaitPlan {
    /// Single-lane bool wait (`wait_avail` / `wait_vacant`).
    Single { threshold: String },
    /// Multi-lane OnEvent with no third field → index wait (ready lane).
    Index { threshold: String },
    /// Multi-lane K-of-N via deprecated `wait_*_bundle` (percent / explicit / full girth).
    Bundle { threshold: String, ready: usize },
}

/// Shared girth + parts → wait plan for Event and Capacity (stops duplicated lookup).
/// `prefer_index_when_no_third`: true for OnEvent (index wait), false for OnCapacity (full-girth bundle).
fn bundle_wait_plan(girth: usize, parts: &[String], prefer_index_when_no_third: bool) -> BundleWaitPlan {
    let threshold = parts.get(1).cloned().unwrap_or_else(|| "1".to_string());
    if girth <= 1 {
        return BundleWaitPlan::Single { threshold };
    }
    if parts.len() <= 2 {
        if prefer_index_when_no_third {
            BundleWaitPlan::Index { threshold }
        } else {
            BundleWaitPlan::Bundle {
                threshold,
                ready: girth,
            }
        }
    } else {
        let ready = ready_count_from_third(girth, &parts[2]);
        BundleWaitPlan::Bundle { threshold, ready }
    }
}

/// Percent or explicit count for K-of-N, clamped to `[1, girth]`.
fn ready_count_from_third(girth: usize, third: &str) -> usize {
    let raw = if let Some(p) = extract_percent(third.to_string()) {
        (girth as f32 * p) as usize
    } else if let Ok(n) = third.parse::<usize>() {
        n
    } else {
        girth
    };
    raw.clamp(1, girth.max(1))
}

fn emit_event_wait(name: &str, plan: BundleWaitPlan, index_decls: &mut Vec<String>) -> String {
    match plan {
        BundleWaitPlan::Single { threshold } => {
            format!("actor.wait_avail(&mut {name}_rx,{threshold})")
        }
        BundleWaitPlan::Index { threshold } => {
            let idx_var = format!("{name}_idx");
            let decl = format!("    let mut {idx_var} = None;\n");
            if !index_decls.iter().any(|d| d.contains(&idx_var)) {
                index_decls.push(decl);
            }
            let girth_const = format!("{}_RX_GIRTH", name.to_uppercase());
            format!(
                "wait_for_index!(actor.wait_avail_index(&mut {name}_rx, &index_wait_counts_uniform_usize({threshold}, {girth_const})) => {idx_var})"
            )
        }
        BundleWaitPlan::Bundle { threshold, ready } => {
            format!("actor.wait_avail_bundle(&mut {name}_rx,{threshold},{ready})")
        }
    }
}

fn emit_capacity_wait(name: &str, plan: BundleWaitPlan) -> String {
    match plan {
        BundleWaitPlan::Single { threshold } => {
            format!("actor.wait_vacant(&mut {name}_tx,{threshold})")
        }
        BundleWaitPlan::Bundle { threshold, ready } => {
            format!("actor.wait_vacant_bundle(&mut {name}_tx,{threshold},{ready})")
        }
        BundleWaitPlan::Index { threshold } => {
            // Unreachable for OnCapacity; never emit wait_vacant_index.
            warn!("internal: Capacity plan unexpectedly Index for {name}; emitting vacant bundle");
            format!("actor.wait_vacant_bundle(&mut {name}_tx,{threshold},1)")
        }
    }
}

fn build_driver_block(actor: &Actor) -> String {
    let mut at_least_every: Option<String> = None;
    let mut andy_drivers: Vec<String> = Vec::new();
    let mut index_decls: Vec<String> = Vec::new();

    actor.driver.iter().for_each(|f| {
        match f {
            ActorDriver::AtLeastEvery(d) => {
                at_least_every = Some(format!(
                    "actor.wait_periodic(Duration::from_millis({:?}))",
                    d.as_millis()
                ));
            }
            ActorDriver::AtMostEvery(d) => {
                andy_drivers.push(format!(
                    "actor.wait_periodic(Duration::from_millis({:?}))",
                    d.as_millis()
                ));
            }
            ActorDriver::EventDriven(t) => {
                let mut each: Vec<String> = t
                    .iter()
                    .map(|v| {
                        let name = &v[0];
                        let girth = actor
                            .rx_channels
                            .iter()
                            .find(|f| f[0].name == *name)
                            .map(|f| f.len())
                            .unwrap_or(1);
                        if actor.rx_channels.iter().all(|f| f[0].name != *name) {
                            warn!(
                                "Failed to find channel: {}, please fix dot file node label for actor: {}",
                                name, actor.display_name
                            );
                        }
                        let plan = bundle_wait_plan(girth, v, true);
                        emit_event_wait(name, plan, &mut index_decls)
                    })
                    .collect();
                andy_drivers.append(&mut each);
            }
            ActorDriver::CapacityDriven(t) => {
                let mut each: Vec<String> = t
                    .iter()
                    .map(|v| {
                        let name = &v[0];
                        let girth = actor
                            .tx_channels
                            .iter()
                            .find(|f| f[0].name == *name)
                            .map(|f| f.len())
                            .unwrap_or(1);
                        if actor.tx_channels.iter().all(|f| f[0].name != *name) {
                            warn!(
                                "Failed to find channel: {}, please fix dot file node label for actor: {}",
                                name, actor.display_name
                            );
                        }
                        let plan = bundle_wait_plan(girth, v, false);
                        emit_capacity_wait(name, plan)
                    })
                    .collect();
                andy_drivers.append(&mut each);
            }
            ActorDriver::Other(t) => {
                let mut each: Vec<String> = t
                    .iter()
                    .map(|name| format!("actor.call_async({name}())"))
                    .collect();
                andy_drivers.append(&mut each);
            }
        }
    });

    let mut full_driver_block = String::new();
    for decl in &index_decls {
        full_driver_block.push_str(decl);
    }

    if let Some(t) = at_least_every {
        if andy_drivers.is_empty() {
            full_driver_block.push_str("    let clean = await_for_all!(");
            full_driver_block.push_str(&t);
            full_driver_block.push_str(");\n");
        } else {
            // Cap await_for_all_or_proceed_upon! at 5 futures; nest extras in wait_for_all!.
            full_driver_block.push_str("    let clean = await_for_all_or_proceed_upon!(");
            full_driver_block.push_str(&t);
            full_driver_block.push('\n');

            if andy_drivers.len() <= 4 {
                for drv in &andy_drivers {
                    full_driver_block.push(',');
                    full_driver_block.push_str(drv);
                    full_driver_block.push('\n');
                }
            } else {
                warn!(
                    "await_for_all_or_proceed_upon! supports at most 5 futures; nesting {} extras in wait_for_all!",
                    andy_drivers.len() - 3
                );
                for drv in &andy_drivers[..3] {
                    full_driver_block.push(',');
                    full_driver_block.push_str(drv);
                    full_driver_block.push('\n');
                }
                full_driver_block.push_str(",wait_for_all!(");
                for (i, drv) in andy_drivers[3..].iter().enumerate() {
                    if i > 0 {
                        full_driver_block.push_str(", ");
                    }
                    full_driver_block.push_str(drv);
                }
                full_driver_block.push_str(")\n");
            }
            full_driver_block.push_str("    );\n");
        }
    } else {
        full_driver_block.push_str("    let clean = await_for_all!(");
        andy_drivers.iter().enumerate().for_each(|(i, t)| {
            if i > 0 {
                full_driver_block.push_str(",\n");
            }
            full_driver_block.push_str(t);
        });
        full_driver_block.push_str("    );\n");
    }

    full_driver_block
}

// ss[impl tooling.cargo-percent-parse]
fn extract_percent(text: String) -> Option<f32> {
    //if text ends with % we then pars the leading int and divide by 100
    if text.ends_with('%') {
        let text = text.trim_end_matches('%');
        if let Ok(pct) = text.parse::<f32>() {
            Some(pct/100.0)
        } else {
            warn!("Failed to parse percent: {}", text);
            None
        }
    } else {
        // if the text is a decimal less than or equal to 1.0 we return it
        if let Ok(pct) = text.parse::<f32>() {
            if pct <= 1.0 {
                Some(pct)
            } else {
                warn!("Failed to parse percent: {}", text);
                None
            }
        } else {
            warn!("Failed to parse percent: {}", text);
            None
        }
    }


}

// ss[related tooling.cargo-driver-strings]
fn monitor_defs(direction: &str, channels: &[Vec<Channel>]) -> Vec<String> {
  let mut result = Vec::new();
  channels.iter().for_each(|c| {
      if c.len()>1 {
             c.iter()
                 .enumerate()
                 .for_each(|(i,f)| {
                 result.push(format!("{}_{}[{}]",f.name,direction,i));
             });
      } else {
          result.push(format!("{}_{}",c[0].name,direction));
      }
  });

  result
}

// ss[related tooling.cargo-driver-strings]
fn derive_block(copy: bool) -> &'static str {
    match copy {
        true =>  "#[derive(Default,Clone,Debug,Eq,PartialEq,Copy)]\n",
        false => "#[derive(Default,Clone,Debug,Eq,PartialEq)]\n",
    }
}


#[cfg(test)]
// ss[related tooling.cargo-driver-strings]
#[path = "main_code_generation_tests.rs"]
mod code_generation_tests;

#[cfg(test)]
// ss[related tooling.cargo-driver-strings]
#[path = "main_more_tests.rs"]
mod more_tests;



