use mosaico::{Posto, Rett, Tessera, disponi};
fn main() {
    let t: Vec<Tessera> =
        (0..30).map(|i| Tessera { id: i, peso: if i < 3 { 8. } else if i < 12 { 2. } else { 0.55 } }).collect();
    for (w, h) in [(1600., 800.), (1280., 700.), (800., 500.)] {
        let v = disponi(Rett { x: 0., y: 0., w, h }, &t, None);
        let titoli = v.iter().filter(|(_, p)| matches!(p, Posto::SoloTitolo(_))).count();
        let min = v.iter().filter_map(|(_, p)| if let Posto::Intera(r) = p { Some((r.w as u32, r.h as u32)) } else { None }).min();
        println!("{w}x{h}: {} intere, {titoli} solo titolo, intera più piccola {min:?}", 30 - titoli);
    }
}
