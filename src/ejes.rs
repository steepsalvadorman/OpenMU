//! Conversion entre los ejes del MU (Z hacia arriba, 100 unidades por casilla) y los del motor (Y hacia arriba, 1 metro
//! por casilla).

use bevy::prelude::*;

/// Metros por unidad del MU.
pub const U: f32 = 0.01;

pub fn pos(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, -y) * U
}

/// Los angulos de un objeto del MU, en grados, como rotacion del motor.
pub fn rot(a: [f32; 3]) -> Quat {
    Quat::from_rotation_y(a[2].to_radians())
        * Quat::from_axis_angle(Vec3::NEG_Z, a[1].to_radians())
        * Quat::from_rotation_x(a[0].to_radians())
}

/// La misma rotacion en los ejes del MU, para lo que cuelga de un hueso.
pub fn rot_mu(a: [f32; 3]) -> Quat {
    Quat::from_rotation_z(a[2].to_radians())
        * Quat::from_rotation_y(a[1].to_radians())
        * Quat::from_rotation_x(a[0].to_radians())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_rotaciones_coinciden_con_las_del_mu() {
        // Rotar en los ejes del MU y convertir da lo mismo que convertir y rotar en los del motor.
        let a = [30.0, -20.0, 75.0];
        let v = Vec3::new(1.0, 2.0, 3.0);
        let r = rot_mu(a) * v;
        let esperado = Vec3::new(r.x, r.z, -r.y);
        assert!((rot(a) * Vec3::new(v.x, v.z, -v.y) - esperado).length() < 1e-5);
    }
}
