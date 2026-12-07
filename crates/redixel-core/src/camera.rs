use redixel_math::{Mat4, Vec2, Vec3};

/// The smallest zoom and orthographic extent a camera renders with. Zero or
/// less would collapse the view matrix and blank the frame.
const MIN_EXTENT: f32 = 1e-4;

/// Where the 2D world is seen from.
///
/// World coordinates are y-down, like surface pixels. At `zoom` 1 one world
/// unit covers one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2d {
    /// The world point shown at the centre of the surface.
    pub position: Vec2,
    /// Pixels per world unit: 2 doubles the size of everything on screen.
    pub zoom:     f32,
    /// Clockwise rotation of the camera, in radians. The world turns the other way.
    pub rotation: f32,
}

impl Camera2d {
    /// A camera centred on `position`, unzoomed and unrotated.
    pub const fn new(position: Vec2) -> Self {
        Self {
            position,
            zoom: 1.0,
            rotation: 0.0,
        }
    }

    /// How many pixels a world unit covers: the zoom, kept positive and finite.
    pub fn pixels_per_unit(self) -> f32 {
        if self.zoom.is_finite() {
            self.zoom.max(MIN_EXTENT)
        } else {
            1.0
        }
    }

    /// The matrix taking world coordinates to pixels of a `surface`-sized surface.
    pub fn view(self, surface: Vec2) -> Mat4 {
        let zoom: f32 = self.pixels_per_unit();

        Mat4::translate(surface.x / 2.0, surface.y / 2.0, 0.0)
            * Mat4::scale(zoom, zoom, 1.0)
            * Mat4::rotate_z(-self.rotation)
            * Mat4::translate(-self.position.x, -self.position.y, 0.0)
    }

    /// The pixel of a `surface`-sized surface that shows the world point `point`.
    pub fn world_to_screen(self, point: Vec2, surface: Vec2) -> Vec2 {
        let screen: Vec3 = self.view(surface).project_point(Vec3::new(point.x, point.y, 0.0));
        Vec2::new(screen.x, screen.y)
    }

    /// The world point under a pixel, such as the mouse position, of a
    /// `surface`-sized surface.
    pub fn screen_to_world(self, pixel: Vec2, surface: Vec2) -> Vec2 {
        let offset: Vec2 = (pixel - surface / 2.0) / self.pixels_per_unit();
        let (sin, cos): (f32, f32) = self.rotation.sin_cos();

        self.position + Vec2::new(offset.x * cos - offset.y * sin, offset.x * sin + offset.y * cos)
    }
}

impl Default for Camera2d {
    fn default() -> Self {
        Self::new(Vec2::ZERO)
    }
}

/// How a [`Camera3d`] flattens the world onto the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Distant things look smaller. `fov_y` is the full vertical field of
    /// view, in radians.
    Perspective { fov_y: f32 },
    /// Things keep their size at any distance, as isometric and strategy games
    /// want. `height` is how many world units fit the surface vertically.
    Orthographic { height: f32 },
}

/// Where the 3D world is seen from.
///
/// World coordinates are left-handed: `+X` right, `+Y` up and `+Z` forward as
/// seen by the default camera, which sits at the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3d {
    pub position:   Vec3,
    /// The point the camera looks at.
    pub target:     Vec3,
    /// Which way is up on screen. Must not be parallel to the line of sight.
    pub up:         Vec3,
    pub projection: Projection,
    /// Distance to the nearest geometry drawn.
    pub near:       f32,
    /// Distance to the farthest geometry drawn.
    pub far:        f32,
}

impl Camera3d {
    /// A default camera moved to `position` and turned towards `target`.
    pub fn looking_at(position: Vec3, target: Vec3) -> Self {
        Self {
            position,
            target,
            ..Self::default()
        }
    }

    /// The matrix taking world coordinates to the camera's view space.
    pub fn view(self) -> Mat4 {
        Mat4::look_at(self.position, self.target, self.up)
    }

    /// The matrix taking view space to clip space, for a surface `aspect`
    /// times as wide as it is tall.
    pub fn projection_matrix(self, aspect: f32) -> Mat4 {
        match self.projection {
            Projection::Perspective { fov_y } => Mat4::perspective(fov_y, aspect, self.near, self.far),
            Projection::Orthographic { height } => {
                let half_height: f32 = height.max(MIN_EXTENT) / 2.0;
                let half_width: f32 = half_height * aspect;
                let far: f32 = self.far.max(self.near + MIN_EXTENT);
                Mat4::orthographic(-half_width, half_width, -half_height, half_height, self.near, far)
            }
        }
    }

    /// The ray through a pixel, such as the mouse position, of a
    /// `surface`-sized surface.
    pub fn screen_to_ray(self, pixel: Vec2, surface: Vec2) -> Ray {
        let projection: Mat4 = self.projection_matrix(surface.x / surface.y);
        let view: Mat4 = self.view();
        let axis = |row: usize| -> Vec3 { Vec3::new(view.cols[0][row], view.cols[1][row], view.cols[2][row]) };

        let x: f32 = (pixel.x / surface.x * 2.0 - 1.0) / projection.cols[0][0];
        let y: f32 = (1.0 - pixel.y / surface.y * 2.0) / projection.cols[1][1];
        let across: Vec3 = axis(0) * x + axis(1) * y;
        let forward: Vec3 = axis(2);

        match self.projection {
            Projection::Perspective { .. } => Ray {
                origin:    self.position + (forward + across) * self.near,
                direction: (forward + across).normalise(),
            },
            Projection::Orthographic { .. } => Ray {
                origin:    self.position + forward * self.near + across,
                direction: forward,
            },
        }
    }
}

impl Default for Camera3d {
    fn default() -> Self {
        Self {
            position:   Vec3::ZERO,
            target:     Vec3::Z,
            up:         Vec3::Y,
            projection: Projection::Perspective {
                fov_y: 60.0_f32.to_radians(),
            },
            near:       0.1,
            far:        100.0,
        }
    }
}

/// A half-line in the 3D world, for picking what is under the cursor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where the ray starts, on the camera's near plane.
    pub origin:    Vec3,
    /// Unit length.
    pub direction: Vec3,
}

impl Ray {
    /// The point `distance` along the ray.
    pub fn at(self, distance: f32) -> Vec3 {
        self.origin + self.direction * distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACE: Vec2 = Vec2::new(800.0, 600.0);

    fn close_2d(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-2
    }

    fn close_3d(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-2
    }

    #[test]
    fn a_2d_camera_shows_its_position_at_the_centre() {
        let camera: Camera2d = Camera2d {
            position: Vec2::new(120.0, -40.0),
            zoom:     3.0,
            rotation: 0.7,
        };

        assert!(close_2d(camera.world_to_screen(camera.position, SURFACE), SURFACE / 2.0));
    }

    #[test]
    fn zoom_scales_around_the_centre() {
        let camera: Camera2d = Camera2d {
            zoom: 2.0,
            ..Camera2d::new(Vec2::ZERO)
        };

        assert!(close_2d(
            camera.world_to_screen(Vec2::new(10.0, 5.0), SURFACE),
            Vec2::new(420.0, 310.0)
        ));
    }

    #[test]
    fn a_camera_centred_on_the_surface_matches_having_none() {
        let camera: Camera2d = Camera2d::new(SURFACE / 2.0);
        assert!(close_2d(
            camera.world_to_screen(Vec2::new(17.0, 23.0), SURFACE),
            Vec2::new(17.0, 23.0)
        ));
    }

    #[test]
    fn screen_to_world_undoes_the_view() {
        let camera: Camera2d = Camera2d {
            position: Vec2::new(-30.0, 75.0),
            zoom:     1.7,
            rotation: -1.1,
        };

        for point in [Vec2::ZERO, Vec2::new(50.0, 80.0), Vec2::new(-200.0, 33.0)] {
            let back: Vec2 = camera.screen_to_world(camera.world_to_screen(point, SURFACE), SURFACE);
            assert!(close_2d(back, point), "{point:?} came back as {back:?}");
        }
    }

    #[test]
    fn a_degenerate_zoom_stays_finite() {
        for zoom in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let camera: Camera2d = Camera2d {
                zoom,
                ..Camera2d::default()
            };
            let point: Vec2 = camera.screen_to_world(Vec2::ZERO, SURFACE);
            assert!(point.x.is_finite() && point.y.is_finite(), "zoom {zoom}");
        }
    }

    #[test]
    fn the_default_3d_camera_leaves_the_world_as_view_space() {
        assert_eq!(Camera3d::default().view(), Mat4::IDENTITY);
    }

    #[test]
    fn the_centre_ray_points_at_the_target() {
        let perspective: Camera3d = Camera3d::looking_at(Vec3::new(3.0, 4.0, -5.0), Vec3::new(1.0, 0.0, 2.0));
        let orthographic: Camera3d = Camera3d {
            projection: Projection::Orthographic { height: 10.0 },
            ..perspective
        };

        for camera in [perspective, orthographic] {
            let ray: Ray = camera.screen_to_ray(SURFACE / 2.0, SURFACE);
            let expected: Vec3 = (camera.target - camera.position).normalise();
            assert!(close_3d(ray.direction, expected), "{camera:?}: {ray:?}");
        }
    }

    #[test]
    fn a_ray_passes_through_the_world_point_its_pixel_shows() {
        let point: Vec3 = Vec3::new(0.8, -0.5, 1.5);
        let perspective: Camera3d = Camera3d::looking_at(Vec3::new(2.0, 3.0, -4.0), Vec3::ZERO);
        let orthographic: Camera3d = Camera3d {
            projection: Projection::Orthographic { height: 10.0 },
            ..perspective
        };

        for camera in [perspective, orthographic] {
            let clip: Vec3 = (camera.projection_matrix(SURFACE.x / SURFACE.y) * camera.view()).project_point(point);
            let pixel: Vec2 = Vec2::new((clip.x + 1.0) / 2.0 * SURFACE.x, (1.0 - clip.y) / 2.0 * SURFACE.y);

            let ray: Ray = camera.screen_to_ray(pixel, SURFACE);
            let along: f32 = (point - ray.origin).dot(ray.direction);
            assert!(close_3d(ray.at(along), point), "{ray:?} misses {point:?}");
        }
    }

    #[test]
    fn rays_survive_a_far_plane_out_of_proportion() {
        let camera: Camera3d = Camera3d {
            near: 0.001,
            far: 1e6,
            ..Camera3d::looking_at(Vec3::new(30.0, 40.0, -50.0), Vec3::new(1.0, 0.0, 2.0))
        };
        let ray: Ray = camera.screen_to_ray(SURFACE / 2.0, SURFACE);
        assert!(
            close_3d(ray.direction, (camera.target - camera.position).normalise()),
            "{ray:?}"
        );
    }

    #[test]
    fn orthographic_height_spans_the_surface() {
        let camera: Camera3d = Camera3d {
            projection: Projection::Orthographic { height: 10.0 },
            ..Camera3d::default()
        };
        let top: Vec3 = camera.projection_matrix(2.0).project_point(Vec3::new(10.0, 5.0, 50.0));
        assert!((top.x - 1.0).abs() < 1e-4 && (top.y - 1.0).abs() < 1e-4, "{top:?}");
    }
}
