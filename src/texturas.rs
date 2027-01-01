//! Reduce las texturas de los personajes a varios tamanos, para que no parpadeen a lo lejos. Las de los mapas llegan ya
//! reducidas de `preparar.rs`.

use bevy::{
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::TextureFormat,
};

pub struct TexturasPlugin;

impl Plugin for TexturasPlugin {
    fn build(&self, app: &mut App) {
        // En el mismo fotograma en que se cargan: despues, los materiales ya habrian enlazado la version sin reducir.
        app.add_systems(Last, reducir);
    }
}

const CARPETAS: [&str; 2] = ["Player", "Item"];

fn reducir(mut eventos: MessageReader<AssetEvent<Image>>, mut imagenes: ResMut<Assets<Image>>, assets: Res<AssetServer>) {
    let nuevas: Vec<_> = eventos
        .read()
        .filter_map(|e| match e {
            AssetEvent::Added { id } => Some(*id),
            _ => None,
        })
        .filter(|id| assets.get_path(*id).is_some_and(|p| CARPETAS.iter().any(|c| p.path().starts_with(c))))
        .collect();
    for id in nuevas {
        let Some(mut imagen) = imagenes.get_mut(id) else { continue };
        let imagen = &mut *imagen;
        imagen.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: 8,
            ..default()
        });
        let formato = imagen.texture_descriptor.format;
        if formato != TextureFormat::Rgba8UnormSrgb || imagen.texture_descriptor.mip_level_count != 1 {
            continue;
        }
        let (mut ancho, mut alto) = (imagen.width() as usize, imagen.height() as usize);
        let Some(datos) = imagen.data.as_mut() else { continue };
        let mut nivel = datos.clone();
        let mut niveles = 1;
        while ancho > 1 || alto > 1 {
            let (a, h) = ((ancho / 2).max(1), (alto / 2).max(1));
            let mut menor = Vec::with_capacity(a * h * 4);
            for y in 0..h {
                for x in 0..a {
                    let en = |dx: usize, dy: usize| {
                        ((y * 2 + dy).min(alto - 1) * ancho + (x * 2 + dx).min(ancho - 1)) * 4
                    };
                    let p = [en(0, 0), en(1, 0), en(0, 1), en(1, 1)];
                    let canal = |c: usize| p.iter().filter_map(|i| nivel.get(i + c)).map(|&v| u32::from(v)).sum::<u32>() / 4;
                    menor.extend((0..4).map(|c| canal(c) as u8));
                }
            }
            datos.extend_from_slice(&menor);
            nivel = menor;
            (ancho, alto) = (a, h);
            niveles += 1;
        }
        imagen.texture_descriptor.mip_level_count = niveles;
    }
}
