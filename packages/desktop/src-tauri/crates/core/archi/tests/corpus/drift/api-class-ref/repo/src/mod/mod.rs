#[path = "mod.i.rs"]
mod _api;

pub use _api::*;

pub fn new(_kind: &str) -> Widget {
    Widget
}

pub fn build() -> String {
    String::new()
}
