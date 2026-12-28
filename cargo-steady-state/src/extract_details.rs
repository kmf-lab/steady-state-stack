//! Reads a DOT design graph and extracts the actors, channels, capacities, and driver kinds that the generator needs.

// ss[related tooling.cargo-driver-strings]
use std::cell::RefCell;
use dot_parser::canonical::Graph;
use std::error::Error;
// ss[related tooling.cargo-driver-strings]
use std::time::Duration;
use log::{error, warn};
use num_traits::Zero;
// ss[related tooling.cargo-driver-strings]
use crate::ProjectModel;
use crate::templates::{Actor, ActorDriver, Channel, ConsumePattern};

#[path = "extract_label_parsers.rs"]
mod extract_label_parsers;
use extract_label_parsers::*;

/////////////////////////
////////////////////////
// ss[related tooling.cargo-driver-strings]
pub(crate) fn extract_project_model(name: &str, dot_graph: Graph<(String, String)>) -> Result<ProjectModel, Box<dyn Error>> {

    let empty = "".to_string();
    let nodes:Vec<(&str,Option<usize>,&str)> = dot_graph.nodes.set.iter()
        .filter(|node| !node.0.starts_with("__")) //removes comment nodes
        .map(|node| (node.0, node.1.attr.elems.iter()
                              .find_map(|(key, value)| if "label".eq(key) { Some(value) } else { None }).unwrap_or(&empty)
        )
        )
        .map(|(a,b)| {
                let (name, instance) = extract_trailing_number(a);
                (name, instance, strip_dot_quotes(b.as_str()))
            }
        )
        .collect();
    // Iterate over nodes to populate actors
    #[allow(clippy::type_complexity)]
    let edges:Vec<(&str,Option<usize>,&str,Option<usize>,&str)> = dot_graph.edges.set.iter()
        .filter(|edge| !edge.from.starts_with("__") && !edge.to.starts_with("__")) //removes comment edges
        .map(|edge| (&edge.from, &edge.to, edge.attr.elems
            .iter()
            .find_map(|(key, value)| if "label".eq(key) { Some(value) } else { None }).unwrap_or(&empty)
        ))
        .map(|(a,b,c)| {
            let (a_name, a_instance) = extract_trailing_number(a);
            let (b_name, b_instance) = extract_trailing_number(b);
            (a_name, a_instance, b_name, b_instance, strip_dot_quotes(c.as_str()))
        }
        )
        .collect();


    build_pm(ProjectModel { name: name.to_string(), ..Default::default() }, nodes, edges)
}

// ss[related tooling.cargo-driver-strings]
fn unified_name(name: &str, instance: Option<usize>) -> String {
    if let Some(instance) = instance {
        format!("{}{}", name, instance)
    } else {
        name.to_string()
    }
}
#[allow(clippy::type_complexity)]
// ss[impl tooling.cargo-driver-strings]
fn build_pm(mut pm: ProjectModel, mut nodes: Vec<(&str, Option<usize>, &str)>, mut edges: Vec<(&str, Option<usize>, &str, Option<usize>, &str)>) -> Result<ProjectModel, Box<dyn Error>> {

    nodes.sort(); //to ensure we get the same results on each run
    for (node_name, node_suffix, label_text) in nodes {
        let mod_name = extract_module_name(node_name, label_text);

        // Create an Actor instance based on extracted details
        let actor = Actor {
            display_name: node_name.to_string(),
            display_suffix: node_suffix,
            mod_name,
            rx_channels: Vec::new(),  // Populated later based on edges
            tx_channels: Vec::new(),  // Populated later based on edges
            driver: extract_actor_driver_from_label(label_text),
        };
        pm.actors.push(actor);
    }

    edges.sort(); //to ensure we get the same results on each run
    // Iterate over edges to populate channels
    for (from_name, from_id, to_name, to_id, label_text) in edges {
        //do not include the documentation notes
      //  if !from_name.starts_with("__") && !to_name.starts_with("__") { //not needed since we filter earlier now (still testing)
            let type_name = extract_type_name_from_edge_label(label_text, from_name, to_name);
            let capacity = extract_capacity_from_edge_label(label_text, 8);  // Assuming 8 as default if not specified

            let name = extract_channel_name(label_text, &unified_name(from_name,from_id), &unified_name(to_name,to_id));
            let consume_pattern = extract_consume_pattern_from_label(label_text);

            //we only want the mod name so no need to check the specific suffix because anyone will do
            if let Some(mod_name) = pm.actors.iter().filter(|f| f.display_name.eq(from_name) /*&& f.display_suffix.eq(&from_id)*/ )
                                                    .map(|a| a.mod_name.clone()).next() {
                let to_mod = pm.actors.iter().filter(|f| f.display_name.eq(to_name) /*&& f.display_suffix.eq(&to_id)*/ )
                                        .map(|a| a.mod_name.clone()).next().unwrap_or("unknown".into());

                let mod_name = if mod_name.trim().len().is_zero() { "unknown".to_string() } else { mod_name };
                let to_mod = if to_mod.trim().len().is_zero() { "unknown".to_string() } else { to_mod };

                // Create a Channel instance based on extracted details
                let mut channel = Channel {
                    name,
                    from_mod: mod_name,
                    to_mod,
                    batch_read: 1,  //default replaced later if set
                    batch_write: 1,  //default replaced later if set
                    message_type: type_name,
                    peek: consume_pattern == ConsumePattern::PeekCopy,
                    copy: consume_pattern != ConsumePattern::Take,
                    capacity,
                    bundle_index: -1,
                    rebundle_index: -1,
                    bundle_struct_mod: "".to_string(), //only for bundles
                    to_node: unified_name(to_name,to_id),
                    from_node: unified_name(from_name,from_id),
                    bundle_on_from: RefCell::new(true),
                    is_unbundled: false,
                };

                // Find the actor with the same id as the from node and add the channel to its tx_channels
                if let Some(a) = pm.actors.iter_mut().find(|f| f.display_name.eq(from_name) && f.display_suffix.eq(&from_id) ) {
                    //we found the actor which is the source of this channel

                    //review this actor and see if it has some batched write size
                    a.driver.iter().for_each(|f| {
                        if let ActorDriver::CapacityDriven(pairs) = f {
                            pairs.iter()
                                .filter(|v| v.first().is_some_and(|n| n.eq(&channel.name)))
                                .for_each(|v| {
                                    if let Some(n) = v.get(1).and_then(|s| s.parse().ok()) {
                                        channel.batch_write = n;
                                    }
                                });
                        };
                    });

                    let insert_me_tx_channel = channel.clone();
                    roll_up_bundle(&mut a.tx_channels, insert_me_tx_channel,  false, |_t, _v|
                        true );                        

                }
                if let Some(a) = pm.actors.iter_mut().find(|f| f.display_name.eq(to_name) && f.display_suffix.eq(&to_id) ) {
                    //we found the actor which is the source of this channel

                    //review this actor and see if it has some batched write size
                    a.driver.iter().for_each(|f| {
                        if let ActorDriver::EventDriven(pairs) = f {
                            pairs.iter()
                                .filter(|v| v.first().is_some_and(|n| n.eq(&channel.name)))
                                .for_each(|v| {
                                    if let Some(n) = v.get(1).and_then(|s| s.parse().ok()) {
                                        channel.batch_read = n;
                                    }
                                });
                        };
                    });
                    let mut insert_me_rx_channel = channel.clone();

                    //count the number of channels with the same name and from_node ie the tx end
                    let rx_counter_index = pm.channels.iter()
                        .filter(|f|  f[0].name.eq(&channel.name)          )
                        .map(|f| f.iter()
                                  .filter(|f| f.from_node.eq(&insert_me_rx_channel.from_node))
                                  .count())
                        .max()
                        .unwrap_or(0);
                    insert_me_rx_channel.rebundle_index = rx_counter_index as isize; //for building dynamic bundle if needed

                    roll_up_bundle(&mut a.rx_channels, insert_me_rx_channel, false,|_t, _v|
                        true );
                    //v.iter().all(|g| g.to_node.eq(&t.to_node) && g.to_mod.eq(&t.to_mod)));
                }
                // these are rolled up to define each bundle at the top of main
                // at that point all channels are gathered by name and source node
                roll_up_bundle(&mut pm.channels, channel, false,|t, v| v.iter().all(|g| g.from_node.eq(&t.from_node)));
                //after that point we may reassemble the targets into new bundles.
            } else {
                error!("Failed to find actor: {} {:?}", from_name, from_id);
            }
      //  }
    }
    //now that all bundle_on_from are detected look at the remaining channels to find any
    //that are bundles on the 'to' side and move them to the new group
    //walk pm.channels and if they are bundles of len()>1 move them to the new group if not
    //for each single call roll_up_bundle on to_node. this way we select any and all from bundles first
    let mut new_main_channels: Vec<Vec<Channel>> = Vec::new();
    pm.channels.into_iter().for_each(|mut main_channel| {
        if main_channel.len() > 1 {
            //keep existing bundles based on from
            new_main_channels.push(main_channel);
        } else if let Some(local) = main_channel.pop() {
            //take each single and see if we can roll them up based on to_node
            roll_up_bundle(&mut new_main_channels, local, true, |t, v| {
                let do_add_to_group = v.iter().all(|g| g.to_node.eq(&t.to_node));
                if do_add_to_group && !v.is_empty() {
                    //success we found a to_node bundle so mark the members as such
                    t.bundle_on_from.replace(false);
                    v.iter().for_each(|f| {
                        f.bundle_on_from.replace(false);
                    });
                }
                do_add_to_group
            });
            
            
        }
    });
    pm.channels = new_main_channels;


    // we need to post process the channels now that we know which are bundles
    // find all the non bundles in the main channels list
    pm.channels.iter().for_each(|c| {
        //walk the channels in this group
        for main_channel in c {
            //println!("checking main channel {}", main_channel.name);
           //find the actor that has this channel in its tx_channels
            if let Some(a) = pm.actors.iter_mut().find(|f| f.formal_name().eq(&main_channel.from_node)) {
                //find the channel in the tx_channels and mark it as a bundle
                if let Some(x) = a.tx_channels.iter_mut().find(|f| f[0].name.eq(&main_channel.name)) {
                    x.iter_mut().for_each(|actor_channel| {

                       // println!(" c len is {}", c.len());
                        actor_channel.bundle_on_from.clone_from(&c[0].bundle_on_from);
                        actor_channel.is_unbundled = c.len() == 1;
                        
                        if !actor_channel.is_unbundled {
                            // if bundled we need the main index values copied in
                            actor_channel.bundle_index = main_channel.bundle_index;
                            actor_channel.rebundle_index = main_channel.rebundle_index;
                        
                            // if bundled then we need to know the struct mod name
                            actor_channel.bundle_struct_mod.clone_from(&c[0].from_mod);  
                        }
                    });
                }
            }
            //find the actor that has this channel in its rx_channels
            if let Some(a) = pm.actors.iter_mut().find(|f| f.formal_name().eq(&main_channel.to_node)) {
                //find the channel in the rx_channels and mark it as a bundle
                if let Some(x) = a.rx_channels.iter_mut().find(|f| f[0].name.eq(&main_channel.name)) {
                    x.iter_mut().for_each(|f| {
                        f.bundle_on_from.clone_from(&c[0].bundle_on_from);
                        f.is_unbundled = c.len() == 1;
                    });
                }
            }
        }
    });

    Ok(pm)
}


/// This function is used to roll up channels into bundles and is important for the code generation
/// Some Channels are grouped into vecs because they are all the same and either originate
/// or terminate at the same actor. This simplifies code to allow for indexing of channels.
// ss[impl tooling.cargo-bundle-codegen]
fn roll_up_bundle(collection: &mut Vec<Vec<Channel>>, mut insert_me: Channel, index: bool, group_by: fn(&Channel, &Vec<Channel>) -> bool) {

        if let Some(x) = collection.iter_mut().find(|f| {

            f[0].name.eq(&insert_me.name) // we all agree on the name
                && f[0].capacity.eq(&insert_me.capacity) // we all agree on the capacity
                && f[0].message_type.eq(&insert_me.message_type) // we should all agree on the type
                && group_by(&insert_me, f)
        } )

        { //this is clearly part of the same bundle
            //before doing the push we need to confirm we all have the same capacity and from_mod

            //update all others to our desired greater capacity, ie all are expanded to match the longest
            if insert_me.capacity > x[0].capacity {
                x.iter_mut().for_each(|f| f.capacity = insert_me.capacity );
            } else {
                insert_me.capacity = x[0].capacity;
            }
            //update all to match the copy boolean in the bundle
            if insert_me.copy != x[0].copy {
                if x[0].copy {
                    insert_me.copy = true;
                } else {
                    x.iter_mut().for_each(|f| f.copy = true );
                }
            }
            x.push(insert_me);
            if index {
                x.iter_mut().enumerate().for_each(|(i,f)| {
                    f.rebundle_index = i as isize;
                    f.bundle_index = i as isize;
                } );
            } else {
                //keep our re-bundle_index unchanged
                //restore all to -1 since we now know this is a bundle for sure.
                x.iter_mut().for_each(|f| f.bundle_index = -1 );
            }
        } else {
            insert_me.bundle_index = 0;
            if collection.is_empty() {
                // only needed for circular references pointing to self
                if insert_me.from_mod.eq(&insert_me.to_mod) {
                    let (an,_ai) = extract_trailing_number(&insert_me.from_node);
                    let (bn,_bi) = extract_trailing_number(&insert_me.to_node);
                    if an.eq(bn) {
                        insert_me.is_unbundled = true;
                    }
                }
            }
            collection.push(vec![insert_me]);


        }



}
////////
///////


#[cfg(test)]
// ss[related tooling.cargo-driver-strings]
#[path = "extract_details_tests.rs"]
mod tests;

#[cfg(test)]
// ss[related tooling.cargo-driver-strings]
#[path = "extract_details_additional_tests.rs"]
mod additional_tests;


