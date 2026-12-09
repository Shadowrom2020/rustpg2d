// temporary: prints a map's wall pieces and rooms
use rustpg_engine::rooms::Rooms;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = rustpg_engine::project::Project::load(std::path::Path::new(&a[1])).unwrap();
    let m = p.load_map(&a[2]).unwrap();
    let walls = Rooms::walls(&m, &p.db);
    println!("{}x{} walls {}", m.width, m.height, walls.len());
    for r in &walls { println!("{:.1},{:.1} {:.1}x{:.1}", r.x, r.y, r.w, r.h); }
    let r = Rooms::of(&m, &p.db);
    println!("count {}", r.count);
    for y in 0..m.height as i32 { let s: String = (0..m.width as i32).map(|x| match r.tile(x, y) { Some(n) => char::from(b'0' + n as u8), None => '.' }).collect(); println!("{s}"); }
}
