//! Eight-cell stencils printed at twice size. One shared texture per formation.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use sim::UnitKind;
use std::collections::HashMap;

pub(super) type Icons = HashMap<UnitKind, Handle<Image>>;

pub(super) fn draw(images: &mut Assets<Image>) -> Icons {
    UnitKind::ALL
        .into_iter()
        .map(|kind| {
            let pixels = stencil(kind)
                .bytes()
                .flat_map(|b| [255, 255, 255, if b == b'#' { 255 } else { 0 }])
                .collect();
            let mut image = Image::new(
                Extent3d {
                    width: 8,
                    height: 8,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.sampler = ImageSampler::nearest();
            (kind, images.add(image))
        })
        .collect()
}

pub(super) fn icon(image: &Handle<Image>, tint: Color) -> impl Bundle {
    (
        Node {
            width: px(16),
            height: px(16),
            flex_shrink: 0.,
            ..default()
        },
        ImageNode::new(image.clone()).with_color(tint),
    )
}

#[rustfmt::skip]
pub(crate) fn stencil(kind: UnitKind) -> &'static str {
    use UnitKind::*;
    match kind {
        Line => "........\
                 ...##...\
                 ##.##.##\
                 ##.##.##\
                 ##.##.##\
                 ##.##.##\
                 ...##...\
                 ........",
        Skirmisher => "........\
                       ......##\
                       .....##.\
                       .##.##..\
                       ...##...\
                       ##.##...\
                       ..##....\
                       ........",
        Heavy => "........\
                  ..####..\
                  .######.\
                  ########\
                  ########\
                  ........\
                  ########\
                  ........",
        Walker => "..####..\
                   .######.\
                   .######.\
                   ..####..\
                   .##..##.\
                   ##....##\
                   ##....##\
                   ###..###",
        Support => "...##...\
                    ..####..\
                    ..####..\
                    ...##...\
                    #......#\
                    ##....##\
                    .######.\
                    ...##...",
        Breacher => ".##.....\
                     .####...\
                     ..####..\
                     ##..####\
                     ##..####\
                     ..####..\
                     .####...\
                     .##.....",
        Siege => ".....###\
                  ....###.\
                  ...###..\
                  ..###...\
                  .###....\
                  .##.....\
                  #######.\
                  #######.",
        Carrier => "........\
                    #..##..#\
                    #..##..#\
                    #......#\
                    ########\
                    .######.\
                    .##..##.\
                    ........",
    }
}
