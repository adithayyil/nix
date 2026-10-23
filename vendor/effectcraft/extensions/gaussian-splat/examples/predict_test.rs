use effectcraft_gaussian_splat::predict;

fn main() {
    let path = std::env::args().nth(1).expect("image path");
    let started = std::time::Instant::now();
    let rec = predict::reconstruct(std::path::Path::new(&path)).expect("reconstruct");
    let t2 = std::time::Instant::now();
    let _ = predict::reconstruct(std::path::Path::new(&path)).expect("reconstruct 2");
    println!("second run (warm): {:.1?}", t2.elapsed());
    println!("reconstructed in {:.1?}: {}/{} splats kept", started.elapsed(), rec.kept, predict::MODEL_SPLATS);
    let b = rec.splats.bounds().expect("bounds");
    println!("bounds: {:?}", ((b.0), (b.1)));
    println!("scale range: min {:?} max {:?}", 
        rec.splats.scale.iter().fold([f32::MAX;3], |a, s| [a[0].min(s[0]), a[1].min(s[1]), a[2].min(s[2])]),
        rec.splats.scale.iter().fold([0f32;3], |a, s| [a[0].max(s[0]), a[1].max(s[1]), a[2].max(s[2])]));
    println!("alpha range: {:.3}..{:.3}", rec.splats.alpha.iter().cloned().fold(f32::MAX, f32::min), rec.splats.alpha.iter().cloned().fold(0f32, f32::max));
    let out = predict::export_path(std::path::Path::new(&path));
    predict::write_ply(&rec.raw, &out).expect("write ply");
    println!("exported: {}", out.display());
}
