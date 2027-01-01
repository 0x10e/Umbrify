//! Minimal baseline binary without referencing `umbrify_ext` used to measure
//! the release binary size delta added by `umbrify-ext` + QuickJS-NG.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::hint::black_box(&args);
    println!("baseline {}", args.len());
}
