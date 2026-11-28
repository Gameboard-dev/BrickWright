//! The depthwise cross-section: the section across a band. A band is as wide as
//! its thickness and as deep as its depth, and its section is that
//! rectangle unless it is rounded to the oval that just fits in it: as a
//! round tube, or by level bands that step in towards its top and its
//! foot. A circle, an arch and a spline are bands.

pub(crate) mod rounded;
pub(crate) mod tube;

/// The profiles a band can have, as a setting's words, and the place of
/// each among them.
pub const PROFILES: &[&str] = &["none", "tube", "bands"];
pub const NONE: i64 = 0;
pub const TUBE: i64 = 1;
pub const BANDS: i64 = 2;

/// The level layers a band is built of, from its foot up: each from one
/// height to another, and how wide the band is there. Every layer is as
/// much narrower on one side as on the other, so the band keeps its
/// middle.
///
/// A band that is not `stepped` is one layer. Stepped, a layer a
/// microbrick deep is as wide as the oval is at the layer's middle
/// height, to the nearest that leaves whole microbricks either side, and
/// layers of one width that lie together are one. A microbrick is the
/// least a brick can be deep, so a band has no more steps than its depth
/// has layers for: at a depth of 4 it has four layers, two widths, and
/// one step each side of its top and of its foot.
/// https://en.wikipedia.org/wiki/Ellipse#Standard_equation
pub fn layers(stepped: bool, thickness: i64, depth: i64) -> Vec<(i32, i32, i64)> {
    if !stepped {
        return vec![(0, depth as i32, thickness)];
    }
    let half = depth as f64 / 2.0;
    let width = |layer: i64| {
        let off = (layer as f64 + 0.5 - half) / half;
        let narrower = thickness as f64 * (1.0 - (1.0 - off * off).sqrt());
        // An odd thickness is one wide at the least, and an even one two.
        (thickness - 2 * (narrower / 2.0).round() as i64).max(2 - thickness % 2)
    };
    let mut layers: Vec<(i32, i32, i64)> = Vec::new();
    for layer in 0..depth {
        match layers.last_mut() {
            Some(last) if last.2 == width(layer) => last.1 += 1,
            _ => layers.push((layer as i32, layer as i32 + 1, width(layer))),
        }
    }
    layers
}

/// The solid of a band that lies flat, with the region the band is where
/// it is so wide: a slab to each of its [`layers`], or as a round tube,
/// its outlines stacked and joined by sloped bricks (see
/// [`rounded`]). A tube the lattice has no room for is built in
/// stepped bands.
pub fn band(
    profile: i64,
    thickness: i64,
    depth: i64,
    colour: [u8; 4],
    region: impl Fn(i64) -> crate::region::Region,
) -> crate::solid::Solid {
    let rounded = (profile == TUBE).then(|| {
        let chamfer = tube::chamfer(thickness as i32, depth as i32);
        let pieces = crate::solid::pieces(&region(thickness));
        rounded::band(&pieces, chamfer, depth as i32, colour)
    });
    if let Some(bricks) = rounded.flatten() {
        return crate::solid::Solid { bricks: crate::merge::merge(bricks), ..Default::default() };
    }
    let slab =
        |(from, to, width)| crate::solid::Slab { region: region(width), axis: 2, from, to, colour };
    let slabs = layers(profile != NONE, thickness, depth).into_iter().map(slab).collect();
    crate::solid::Solid::of(slabs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounded, the layers fill the depth with no gap, are widest at the
    /// middle and as wide as asked there, narrow evenly towards the top
    /// and the foot, and hold nearly the area of the oval: within an
    /// eighth, since a layer is narrowed two microbricks at a time.
    #[test]
    fn the_layers_step_in_as_an_oval_does() {
        assert_eq!(layers(false, 8, 20), [(0, 20, 8)]);
        for (thickness, depth) in [(8, 20), (20, 8), (9, 9), (40, 41), (1, 6), (6, 1)] {
            let layers = layers(true, thickness, depth);
            assert_eq!((layers[0].0, layers[layers.len() - 1].1), (0, depth as i32));
            assert!(layers.windows(2).all(|pair| pair[0].1 == pair[1].0 && pair[0].2 != pair[1].2));
            let widths: Vec<i64> = layers.iter().map(|layer| layer.2).collect();
            let widest =
                widths.iter().position(|width| *width == thickness).expect("as wide as asked");
            assert!(widths[..=widest].windows(2).all(|pair| pair[0] < pair[1]), "{widths:?}");
            assert!(widths[widest..].windows(2).all(|pair| pair[0] > pair[1]), "{widths:?}");
            let mirrored: Vec<i64> = widths.iter().rev().copied().collect();
            assert_eq!(widths, mirrored, "the same from the top as from the foot");
            assert!(widths.iter().all(|width| (thickness - width) % 2 == 0 && *width > 0));
            let area: i64 = layers.iter().map(|(from, to, width)| (to - from) as i64 * width).sum();
            let oval = std::f64::consts::PI / 4.0 * (thickness * depth) as f64;
            // A band a microbrick or two wide or deep cannot be narrowed.
            if thickness.min(depth) > 6 {
                assert!((area as f64 / oval - 1.0).abs() < 0.12, "{thickness} by {depth}: {area}");
            }
        }
    }
}
