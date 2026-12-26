//! Units the data draws as Granny models instead of sprites: the Emperium, the guardians and the guild flags. Each is a
//! still mesh in its bind pose, standing on its cell, turned by its facing, lit by the map's light and depth-tested like
//! the map's own models.
//!
//! ponytail: no animation (the flag doesn't wave), no skeleton; the guild flag's emblem plate isn't the guild's emblem (the
//! file's own picture of it is blank).

use image::RgbaImage;
use rustnarok_client::gr2::{self, Model};
use rustnarok_client::grf::Grf;

use crate::render::{Gpu, Texture};
use crate::world::{MeshVertex, Vector};

/// World units per model unit. ponytail: a guess (the models are in inches and nothing in the data says how big a cell
/// is to them); the Emperium comes out about a cell and a half wide.
pub const SCALE: f32 = 0.7;
/// The folder the models' textures are in.
const TEXTURES: &str = "data\\texture\\기타마을\\";
const GREY: [u8; 4] = [150, 150, 150, 255];

/// Whether a job's name from the data is a Granny model rather than a sprite.
pub fn is_model(name: &str) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".gr2")
}

/// A model's file in the data.
pub fn model_path(name: &str) -> String {
    format!("data\\model\\3dmob\\{name}")
}

/// The texture files a mesh's exporter file name can mean, best first: the same name as a bitmap, and with the `_01`
/// the Emperium's has.
pub fn texture_paths(exporter_name: &str) -> Vec<String> {
    let base = gr2::base_name(exporter_name);
    vec![format!("{TEXTURES}{base}.bmp"), format!("{TEXTURES}{base}_01.bmp")]
}

/// A vertex in world units, the model standing on the origin facing south (+z is north, y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub position: Vector,
    pub normal: Vector,
    pub uv: [f32; 2],
}

/// The model's axes as the world has them: its right is west (the model is seen from its front), its up is up and its
/// front is south.
fn to_world([x, y, z]: Vector) -> Vector {
    [-x, z, -y]
}

/// Turns about the vertical so that what faced south faces `rot` degrees (0 south, 90 east).
pub fn turn([x, y, z]: Vector, rot: f32) -> Vector {
    let (sin, cos) = rot.to_radians().sin_cos();
    [x * cos - z * sin, y, x * sin + z * cos]
}

/// The pieces of a model by texture file name: the corners of each triangle, in world units.
pub fn parts(model: &Model) -> Vec<(String, Vec<Corner>)> {
    let mut parts: Vec<(String, Vec<Corner>)> = Vec::new();
    for mesh in &model.meshes {
        for (first, count, texture) in &mesh.groups {
            let index = parts.iter().position(|(name, _)| name == texture).unwrap_or_else(|| {
                parts.push((texture.clone(), Vec::new()));
                parts.len() - 1
            });
            for triangle in &mesh.triangles[*first..first + count] {
                for &corner in triangle {
                    let vertex = &mesh.vertices[corner as usize];
                    parts[index].1.push(Corner {
                        position: to_world(vertex.position).map(|value| value * SCALE),
                        normal: to_world(vertex.normal),
                        // v counts down from the top of the picture, as the pictures decode.
                        uv: vertex.uv,
                    });
                }
            }
        }
    }
    parts.retain(|(_, corners)| !corners.is_empty());
    parts
}

/// min(1, d · diffuse + ambient) per channel, d the normal's light (the map's light: the direction toward it, then
/// its ambient and diffuse colours).
pub fn lit(normal: Vector, (direction, ambient, diffuse): (Vector, [f32; 3], [f32; 3])) -> [f32; 3] {
    let length = normal.iter().map(|value| value * value).sum::<f32>().sqrt().max(1e-6);
    let d = (normal.iter().zip(direction).map(|(a, b)| a * b).sum::<f32>() / length).max(0.0);
    std::array::from_fn(|channel| (d * diffuse[channel] + ambient[channel]).min(1.0))
}

/// The picture on the parts named `file`: the one the model carries first, then a bitmap of the same name in the data.
fn skin(grf: &Grf, model: &Model, file: &str) -> Option<RgbaImage> {
    let embedded = model.textures.iter().find(|(name, _)| name == file);
    embedded
        .and_then(|(_, image)| RgbaImage::from_raw(image.width as u32, image.height as u32, image.rgba.clone()))
        .or_else(|| texture_paths(file).iter().find_map(|path| crate::render::load_image(grf, path).ok()))
}

/// A picture of the model `name` for a window, `side` px: turned a little to its side and seen from a little above.
pub fn portrait(grf: &Grf, name: &str, side: u32) -> Option<RgbaImage> {
    let model = Model::parse(&grf.read(&model_path(name)).ok()?).ok()?;
    let parts: Vec<_> = parts(&model).into_iter().map(|(file, corners)| (skin(grf, &model, &file), corners)).collect();
    paint(&parts, side)
}

fn paint(parts: &[(Option<RgbaImage>, Vec<Corner>)], side: u32) -> Option<RgbaImage> {
    const TURN: f32 = 30.0;
    const ABOVE: f32 = 25.0;
    const LIGHT: (Vector, [f32; 3], [f32; 3]) = ([-0.4, 0.75, -0.53], [0.5; 3], [0.65; 3]);
    let (sin, cos) = ABOVE.to_radians().sin_cos();
    // Across, down, and how near it is.
    let seen = |corner: &Corner| {
        let [x, y, z] = turn(corner.position, TURN);
        [x, -(y * cos + z * sin), y * sin - z * cos]
    };
    let every = || parts.iter().flat_map(|(_, corners)| corners).map(seen);
    let low = every().reduce(|a, b| std::array::from_fn(|axis| a[axis].min(b[axis])))?;
    let high = every().reduce(|a, b| std::array::from_fn(|axis| a[axis].max(b[axis])))?;
    let scale = (side as f32 - 2.0) / (high[0] - low[0]).max(high[1] - low[1]).max(1e-6);
    let start = [0, 1].map(|axis| (side as f32 - (high[axis] - low[axis]) * scale) * 0.5 - low[axis] * scale);
    let mut image = RgbaImage::new(side, side);
    let mut near = vec![f32::NEG_INFINITY; (side * side) as usize];
    for (skin, corners) in parts {
        for triangle in corners.as_chunks::<3>().0 {
            let at = triangle.each_ref().map(seen).map(|[x, y, depth]| [x * scale + start[0], y * scale + start[1], depth]);
            let cross = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let area = cross(at[0], at[1], at[2][0], at[2][1]);
            if area.abs() < 1e-6 {
                continue;
            }
            let light = triangle.each_ref().map(|corner| lit(turn(corner.normal, TURN), LIGHT));
            let span = |axis: usize| {
                let ends = at.map(|point| point[axis]);
                let from = ends.into_iter().fold(f32::MAX, f32::min).floor().max(0.0) as u32;
                from..(ends.into_iter().fold(0.0, f32::max).ceil() as u32 + 1).min(side)
            };
            for (y, x) in span(1).flat_map(|y| span(0).map(move |x| (y, x))) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let share = [cross(at[1], at[2], px, py), cross(at[2], at[0], px, py), cross(at[0], at[1], px, py)].map(|part| part / area);
                if share.iter().any(|&part| part < 0.0) {
                    continue;
                }
                let mix = |values: [f32; 3]| values.iter().zip(share).map(|(value, part)| value * part).sum::<f32>();
                let depth = mix(at.map(|point| point[2]));
                let behind = &mut near[(y * side + x) as usize];
                if depth <= *behind {
                    continue;
                }
                let color = skin.as_ref().map_or(GREY, |skin| {
                    let [u, v] = [0, 1].map(|axis| mix(triangle.each_ref().map(|corner| corner.uv[axis])).rem_euclid(1.0));
                    let pick = |share: f32, size: u32| ((share * size as f32) as u32).min(size - 1);
                    skin.get_pixel(pick(u, skin.width()), pick(v, skin.height())).0
                });
                if color[3] < 128 {
                    continue;
                }
                *behind = depth;
                let shade = [0, 1, 2].map(|channel| (f32::from(color[channel]) * mix(light.map(|light| light[channel]))).min(255.0) as u8);
                image.put_pixel(x, y, image::Rgba([shade[0], shade[1], shade[2], 255]));
            }
        }
    }
    Some(image)
}

/// A model ready to draw.
pub struct Prop {
    parts: Vec<(Texture, Vec<Corner>)>,
    low: Vector,
    high: Vector,
}

impl Prop {
    pub fn load(gpu: &Gpu, grf: &Grf, name: &str) -> Option<Self> {
        let model = Model::parse(&grf.read(&model_path(name)).ok()?).ok()?;
        let parts = parts(&model)
            .into_iter()
            .map(|(file, corners)| {
                let texture = skin(grf, &model, &file).map_or_else(|| gpu.solid(GREY), |image| gpu.texture(&image, true));
                (texture, corners)
            })
            .collect::<Vec<_>>();
        let mut every = parts.iter().flat_map(|(_, corners)| corners.iter().map(|corner| corner.position));
        let first = every.next()?;
        let (low, high) = every.fold((first, first), |(low, high), point| {
            (std::array::from_fn(|axis| low[axis].min(point[axis])), std::array::from_fn(|axis| high[axis].max(point[axis])))
        });
        Some(Self { parts, low, high })
    }

    /// The triangles, per texture, standing at `feet` turned to `rot`, lit by `light`.
    pub fn meshes(&self, feet: Vector, rot: f32, light: (Vector, [f32; 3], [f32; 3])) -> Vec<(&Texture, Vec<MeshVertex>, bool)> {
        self.parts
            .iter()
            .map(|(texture, corners)| {
                let vertices = corners
                    .iter()
                    .map(|corner| {
                        let at = turn(corner.position, rot);
                        let color = lit(turn(corner.normal, rot), light);
                        MeshVertex { position: [feet[0] + at[0], feet[1] + at[1], feet[2] + at[2]], uv: corner.uv, tint: [color[0], color[1], color[2], 1.0] }
                    })
                    .collect();
                (texture, vertices, false)
            })
            .collect()
    }

    /// The corners of the box the model fits in, standing at `feet` turned to `rot`.
    pub fn box_corners(&self, feet: Vector, rot: f32) -> [Vector; 8] {
        std::array::from_fn(|corner| {
            let pick = |axis: usize| if corner >> axis & 1 == 1 { self.high[axis] } else { self.low[axis] };
            let at = turn([pick(0), pick(1), pick(2)], rot);
            [feet[0] + at[0], feet[1] + at[1], feet[2] + at[2]]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vector, b: Vector) {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} != {b:?}");
    }

    #[test]
    fn a_model_faces_south_standing_up() {
        // Granny's front is +y, its right +x and its up +z; the world's south is -z, west -x and up +y.
        near(to_world([0.0, 1.0, 0.0]), [0.0, 0.0, -1.0]);
        near(to_world([1.0, 0.0, 0.0]), [-1.0, 0.0, 0.0]);
        near(to_world([0.0, 0.0, 1.0]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn turning_takes_south_to_the_facing() {
        let south = [0.0, 0.0, -1.0];
        near(turn(south, 0.0), south);
        near(turn(south, 90.0), [1.0, 0.0, 0.0]);
        near(turn(south, 180.0), [0.0, 0.0, 1.0]);
        near(turn([0.0, 2.0, 0.0], 45.0), [0.0, 2.0, 0.0]);
    }

    #[test]
    fn light_is_the_ambient_turned_away_and_capped() {
        let light = ([0.0, 1.0, 0.0], [0.3, 0.3, 0.3], [0.5, 0.5, 0.5]);
        near(lit([0.0, -1.0, 0.0], light), [0.3; 3]);
        near(lit([0.0, 1.0, 0.0], light), [0.8; 3]);
        near(lit([0.0, 50.0, 0.0], ([0.0, 1.0, 0.0], [0.9; 3], [0.5; 3])), [1.0; 3]);
    }

    #[test]
    fn a_portrait_shows_what_is_nearest() {
        // A red sheet facing south, and a larger green one behind it.
        let sheet = |half: f32, z: f32| {
            let corner = |x: f32, y: f32| Corner { position: [x * half, y * half, z], normal: [0.0, 0.0, -1.0], uv: [0.5; 2] };
            let [a, b, c, d] = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            vec![a, b, c, a, c, d]
        };
        let skin = |rgba: [u8; 4]| Some(RgbaImage::from_pixel(2, 2, image::Rgba(rgba)));
        let red = (skin([255, 0, 0, 255]), sheet(1.0, 0.0));
        let green = (skin([0, 255, 0, 255]), sheet(3.0, 0.5));
        for parts in [[red.clone(), green.clone()], [green, red]] {
            let image = paint(&parts, 64).unwrap();
            let [r, g, _, a] = image.get_pixel(32, 32).0;
            assert!(r > 100 && g == 0 && a == 255);
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            assert!(image.pixels().any(|pixel| pixel[1] > 100));
        }
        assert!(paint(&[], 64).is_none());
    }

    #[test]
    fn a_job_name_is_a_model_by_its_extension() {
        assert!(is_model("Empelium90_0.gr2"));
        assert!(is_model("a.GR2"));
        assert!(!is_model("poring"));
        assert!(!is_model(".gr2"));
        assert_eq!(model_path("Kguardian90_7.gr2"), "data\\model\\3dmob\\Kguardian90_7.gr2");
    }

    #[test]
    fn textures_are_the_exporters_name_as_a_bitmap() {
        assert_eq!(
            texture_paths("D:\\ChalesWORK_2003\\0124HG\\guardian copy.tif"),
            vec![format!("{TEXTURES}guardian copy.bmp"), format!("{TEXTURES}guardian copy_01.bmp")]
        );
    }
}
