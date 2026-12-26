//! Dev tool: `cargo run --release --example item_papers -- <data.grf or DATA.INI> <folder>` writes every item's picture as
//! `<grf::content_key>.png`, one for all items that share it, to be enlarged for the skin's `paper` folder.

use rustnarok_client::{grf, lua};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, data, folder] = &args[..] else {
        panic!("usage: item_papers <data.grf or DATA.INI> <folder>");
    };
    let folder = std::path::Path::new(folder);
    let path = std::path::Path::new(data);
    let ini = data.to_lowercase().ends_with(".ini");
    let mut data = if ini { grf::Grf::open_data_ini(data.as_ref(), None) } else { grf::Grf::open(data) }.unwrap();
    // The loose files beside it, as the client reads them.
    data.add_overlay(path.parent().unwrap());
    let items = lua::item_info(&data).unwrap();
    let mut paths: Vec<String> =
        items.values().map(|info| format!("data\\texture\\유저인터페이스\\collection\\{}.bmp", info.resource(true)).to_lowercase()).collect();
    paths.sort();
    paths.dedup();
    let (mut written, mut missing) = (std::collections::HashSet::new(), 0);
    for path in &paths {
        let Some((bytes, picture)) = data.read(path).ok().and_then(|bytes| Some((bytes.clone(), image::load_from_memory(&bytes).ok()?))) else {
            missing += 1;
            continue;
        };
        let key = grf::content_key(&bytes);
        if written.insert(key.clone()) {
            picture.save(folder.join(format!("{key}.png"))).unwrap();
        }
    }
    println!("{} items, {} paths, {missing} missing or unreadable, {} pictures", items.len(), paths.len(), written.len());
}
