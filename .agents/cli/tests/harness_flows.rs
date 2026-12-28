// End-to-end CLI contracts. One test binary lets libtest schedule the
// independent fixtures together, without serializing on process-wide cwd.
#[path = "harness_flows/adaptive.rs"]
mod adaptive;
#[path = "harness_flows/common.rs"]
mod common;
#[path = "harness_flows/evidence.rs"]
mod evidence;
#[path = "harness_flows/flows.rs"]
mod flows;
#[path = "harness_flows/gates.rs"]
mod gates;
#[path = "harness_flows/harness.rs"]
mod harness;
#[path = "harness_flows/routing.rs"]
mod routing;
#[path = "harness_flows/rust_workspace.rs"]
mod rust_workspace;
