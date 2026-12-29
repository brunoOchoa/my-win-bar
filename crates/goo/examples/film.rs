//! Moments of a drop as an SVG, and what an outline costs: `cargo run --release --example film > drop.svg`
use smooth_goo::*;
use std::time::Instant;

fn main() {
    let island = Blob::new(230.0, 560.0, 90.0, 42.0, 21.0);
    let birth = Birth { island, panel: Blob::new(60.0, 120.0, 430.0, 420.0, 38.0), back: false, scale: 1.0, swell: 1.0 };
    let times = [0.0, 0.05, 0.1, 0.16, 0.24, 0.32, 0.4, 0.62];
    println!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2200 1300'><rect width='2200' height='1300' fill='#1b1310'/>");
    for (n, t) in times.iter().enumerate() {
        let mut d = String::new();
        for line in outline(&[island, birth.at(*t).panel]) {
            let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let s = mid(line[line.len() - 1], line[0]);
            d += &format!("M{:.1} {:.1}", s.0, s.1);
            for (i, p) in line.iter().enumerate() {
                let m = mid(*p, line[(i + 1) % line.len()]);
                d += &format!("Q{:.1} {:.1} {:.1} {:.1}", p.0, p.1, m.0, m.1);
            }
            d += "Z";
        }
        let (x, y) = (n % 4 * 550, n / 4 * 640);
        println!("<g transform='translate({x} {y})'><path d='{d}' fill='#ffab3d' fill-opacity='.25' stroke='#ffd9a3' stroke-width='2'/><text x='30' y='50' fill='#fff' font-size='28' font-family='sans-serif'>{:.0} ms</text></g>", t * 1000.0);
    }
    println!("</svg>");
    let start = Instant::now();
    for i in 0..1000 {
        std::hint::black_box(outline(&[island, birth.at(i as f32 * 0.00062).panel]));
    }
    eprintln!("{:.3} ms per outline", start.elapsed().as_secs_f32());
}
