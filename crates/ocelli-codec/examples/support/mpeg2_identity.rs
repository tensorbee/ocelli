/// Reads the documented sixteen-bit marker from a luma plane, the reader
/// the AC7 table and `generate_identity.py` describe: eight blocks in the
/// two top block rows, most significant pair first, the nearest of the
/// four flat levels 16, 89, 162 and 235 per block.
pub fn identity_from_luma(y: &[u8], width: usize) -> Result<u16, String> {
    // The four flat levels with the two-bit pair each one carries, most
    // significant pair first in reading order.
    const PAIRS: [(u16, u32); 4] = [(0, 16), (1, 89), (2, 162), (3, 235)];
    let mut code = 0u16;
    for row in 0..2usize {
        for column in 0..4usize {
            let mut total = 0u32;
            for dy in 0..8usize {
                for dx in 0..8usize {
                    let index = (row * 16 + 4 + dy) * width + column * 16 + 4 + dx;
                    let sample = y
                        .get(index)
                        .copied()
                        .ok_or_else(|| format!("the luma plane holds no sample {index}"))?;
                    total += u32::from(sample);
                }
            }
            // 64 samples of one level sum to the level times 64, and the
            // first of equally near levels wins, the generator's own order.
            let mut best = 0u16;
            let mut best_distance = u32::MAX;
            for (pair, level) in PAIRS {
                let distance = total.abs_diff(level * 64);
                if distance < best_distance {
                    best_distance = distance;
                    best = pair;
                }
            }
            code = code * 4 + best;
        }
    }
    Ok(code)
}
