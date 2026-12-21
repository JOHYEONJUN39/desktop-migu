//! Use the same voice timing as the desktop app for lip sync.
#[path = "../tools/bake_voice.rs"]
mod bake_voice;

fn main() {
    bake_voice::bake(std::path::Path::new(".."));
}
