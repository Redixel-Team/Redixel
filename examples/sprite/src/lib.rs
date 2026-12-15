use redixel::prelude::*;

/// Embedded rather than read from disk: `include_bytes!` resolves at compile
/// time, so the same code ships to desktop, web, Android and iOS.
const CRATE_PNG: &[u8] = include_bytes!("../assets/crate.png");

/// A 16×16 heart on a fully transparent background.
const HEART_PNG: &[u8] = include_bytes!("../assets/heart.png");

/// A heart beating, as eight 16×16 frames in a 4×2 grid of one image.
const HEART_BEAT_PNG: &[u8] = include_bytes!("../assets/heart_beat.png");

/// How many frames of the beating heart show each second.
const BEAT_FPS: f64 = 10.0;

/// Liberation Sans, under the SIL Open Font License in `assets/fonts/LICENSE`.
const FONT_TTF: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Regular.ttf");

/// A whole multiple of the source's 16 texels, so nearest-neighbour
/// magnification lands on exact texel boundaries and the art stays square.
const HEART_SIZE: f32 = 64.0;

const HEART_GAP: f32 = 16.0;
const HEART_MARGIN: f32 = 28.0;
const HEART_COUNT: usize = 5;
const PANEL_PADDING: f32 = 16.0;

/// How fast the arrow keys move the 2D camera, in pixels per second.
const PAN_SPEED: f32 = 400.0;

/// How fast Q and E turn the 2D camera, in radians per second.
const TURN_SPEED: f32 = 1.5;

/// What R renders at: whole, hard-edged pixels at any window size.
const LOW_RESOLUTION: InternalResolution = InternalResolution {
    mode: ScaleMode::Integer,
    ..InternalResolution::new(400, 225)
};

/// Distance from the camera to the centre of the cube, along `+Z`.
const CAMERA_DISTANCE: f32 = 4.0;

/// Half the cube's edge, sized against the 60° vertical field of view so the
/// whole cube stays framed as it spins, corners included.
const CUBE_HALF: f32 = 0.85;

const CUBE_CORNERS: [(f32, f32, f32); 8] = [
    (-1.0, -1.0, -1.0),
    (1.0, -1.0, -1.0),
    (1.0, 1.0, -1.0),
    (-1.0, 1.0, -1.0),
    (-1.0, -1.0, 1.0),
    (1.0, -1.0, 1.0),
    (1.0, 1.0, 1.0),
    (-1.0, 1.0, 1.0),
];

/// The cube's six faces as corner indices in `[top-left, top-right,
/// bottom-left, bottom-right]` order, so every face maps the whole texture the
/// same way up.
const CUBE_FACES: [[usize; 4]; 6] = [
    [3, 2, 0, 1],
    [6, 7, 5, 4],
    [7, 3, 4, 0],
    [2, 6, 1, 5],
    [7, 6, 3, 2],
    [0, 1, 4, 5],
];

/// Texture coordinates for a face's four corners, matching [`CUBE_FACES`]
/// order. `v = 0` is the top of the image.
const FACE_UVS: [Vec2; 4] = [
    Vec2::new(0.0, 0.0),
    Vec2::new(1.0, 0.0),
    Vec2::new(0.0, 1.0),
    Vec2::new(1.0, 1.0),
];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Action {
    Exit,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    TurnLeft,
    TurnRight,
    ToggleLayer,
    ToggleText,
    ToggleResolution,
    ToggleLights,
}

#[derive(Default)]
struct Sprite {
    rotation:  f32,
    camera:    Camera2d,
    as_ui:     bool,
    crate_tex: Option<TextureId>,
    heart_tex: Option<TextureId>,
    beat_tex:  Option<TextureId>,
    beat:      Vec<TextureRegion>,
    font:      Option<FontId>,
    show_text: bool,
    low_res:   bool,
    lights:    bool,
}

impl Sprite {
    /// Moves the 2D camera with the arrow keys, zooms it with the mouse wheel
    /// and turns it with Q and E. Its position is kept relative to the centre
    /// of the surface, so untouched it shows the hearts where they would be
    /// with no camera at all.
    ///
    /// L moves the hearts to the interface layer, which the camera leaves still.
    /// T shows some text, R renders everything at [`LOW_RESOLUTION`], and B
    /// lights it up, with bloom.
    fn move_camera(&mut self, ctx: &mut dyn GameContext<Action>) {
        let dt: f32 = ctx.delta_time() as f32;
        let axis = |negative: Action, positive: Action| -> f32 {
            f32::from(ctx.input().held(positive)) - f32::from(ctx.input().held(negative))
        };
        let pan: Vec2 = Vec2::new(axis(Action::PanLeft, Action::PanRight), axis(Action::PanUp, Action::PanDown));
        let turn: f32 = axis(Action::TurnLeft, Action::TurnRight);

        if ctx.input().just_pressed(Action::ToggleLayer) {
            self.as_ui = !self.as_ui;
        }
        if ctx.input().just_pressed(Action::ToggleText) {
            self.show_text = !self.show_text;
        }
        if ctx.input().just_pressed(Action::ToggleResolution) {
            self.low_res = !self.low_res;
            ctx.set_internal_resolution(self.low_res.then_some(LOW_RESOLUTION));
        }
        if ctx.input().just_pressed(Action::ToggleLights) {
            self.lights = !self.lights;
            ctx.set_bloom(self.lights.then(Bloom::default));
        }

        self.camera.position += pan * (PAN_SPEED * dt);
        self.camera.rotation += turn * TURN_SPEED * dt;
        self.camera.zoom = (self.camera.zoom * 1.1_f32.powf(ctx.input().scroll_delta().y)).clamp(0.1, 10.0);

        let centre: Vec2 = Vec2::new(ctx.surface_width() as f32, ctx.surface_height() as f32) / 2.0;
        ctx.set_camera_2d(
            Layer::WORLD,
            Some(Camera2d {
                position: centre + self.camera.position,
                ..self.camera
            }),
        );
    }

    /// Spins `corner` around the vertical axis and pushes it out in front of
    /// the camera.
    ///
    /// Yaw only, no tilt: the cube stays level with the camera, so it is seen
    /// head-on and the spin alone is what reveals it as a solid rather than a
    /// flat quad.
    fn place(&self, corner: (f32, f32, f32)) -> Vec3 {
        let (x, y, z): (f32, f32, f32) = (corner.0 * CUBE_HALF, corner.1 * CUBE_HALF, corner.2 * CUBE_HALF);

        let yawed_x: f32 = x * self.rotation.cos() + z * self.rotation.sin();
        let yawed_z: f32 = z * self.rotation.cos() - x * self.rotation.sin();

        Vec3::new(yawed_x, y, yawed_z + CAMERA_DISTANCE)
    }

    /// Draws the textured cube. Nothing is culled, so both triangles of a face
    /// are submitted in the order the face table lists its corners; the depth
    /// buffer decides what is actually visible.
    fn draw_cube(&self, ctx: &mut dyn GameContext<Action>, texture: TextureId) {
        let corners: [Vec3; 8] = std::array::from_fn(|i: usize| self.place(CUBE_CORNERS[i]));

        for face in CUBE_FACES.iter() {
            let [tl, tr, bl, br]: [usize; 4] = *face;

            ctx.draw_triangle_3d_textured(
                [corners[tl], corners[tr], corners[bl]],
                [FACE_UVS[0], FACE_UVS[1], FACE_UVS[2]],
                texture,
            );

            ctx.draw_triangle_3d_textured(
                [corners[tr], corners[br], corners[bl]],
                [FACE_UVS[1], FACE_UVS[3], FACE_UVS[2]],
                texture,
            );
        }
    }

    /// Draws additive lights: a beam crossing the cube, which hides the half
    /// behind it, and three overlapping squares that add up to white.
    fn draw_lights(&self, ctx: &mut dyn GameContext<Action>) {
        let (near, far): (f32, f32) = (CAMERA_DISTANCE - 2.0, CAMERA_DISTANCE + 2.0);
        let corners: [Vec3; 4] = [
            Vec3::new(-2.0, 0.1, near),
            Vec3::new(-2.0, -0.1, near),
            Vec3::new(2.0, 0.1, far),
            Vec3::new(2.0, -0.1, far),
        ];
        let bottom: f32 = ctx.surface_height() as f32 - HEART_MARGIN;

        ctx.set_blend(Blend::Additive);
        ctx.draw_triangle_3d(corners[0], corners[1], corners[2], Color::rgb(0.2, 0.6, 1.0));
        ctx.draw_triangle_3d(corners[1], corners[3], corners[2], Color::rgb(0.2, 0.6, 1.0));

        for (step, color) in [(0.0, Color::RED), (0.5, Color::GREEN), (1.0, Color::BLUE)] {
            let position: Vec2 = Vec2::new(HEART_MARGIN, bottom - 2.0 * HEART_SIZE) + Vec2::splat(step * HEART_SIZE);
            ctx.draw_rect(position, Vec2::splat(HEART_SIZE), color);
        }
        ctx.set_blend(Blend::Alpha);
    }

    /// Draws the frame rate in the top-right corner of the interface, and a
    /// caption in the world, which the 2D camera moves and zooms.
    fn draw_texts(&self, ctx: &mut dyn GameContext<Action>, font: FontId) {
        let fps: String = format!("{:.0} FPS", ctx.fps());
        let width: f32 = ctx.measure_text(font, &fps, 32.0).x;
        let right: f32 = ctx.surface_width() as f32 - HEART_MARGIN;

        ctx.set_layer(Layer::UI);
        ctx.draw_text(font, &fps, Vec2::new(right - width, HEART_MARGIN), 32.0, Color::WHITE);

        ctx.set_layer(Layer::WORLD);
        let top: f32 = HEART_MARGIN + HEART_SIZE + 2.0 * PANEL_PADDING;
        for (size, line) in [(16.0, 0.0), (24.0, 24.0), (48.0, 60.0)] {
            let position: Vec2 = Vec2::new(HEART_MARGIN, top + line);
            ctx.draw_text(font, "Coração, ação e emoção", position, size, Color::YELLOW);
        }
    }

    /// Draws a row of 2D hearts over an opaque panel: the image untouched,
    /// colour-modulated, then faded to 60% and 25% through the tint's alpha,
    /// and a last one beating, drawn a frame at a time out of a spritesheet.
    ///
    /// Tint is a multiply, so from a red source every colour lands in the same
    /// family of darker reds — alpha is the axis that separates the row.
    ///
    /// Each shows the panel through its transparent border rather than a red
    /// box, which is the alpha channel being honoured. 2D neither tests nor
    /// writes depth, so painter order alone puts these over the cube.
    fn draw_hearts(&self, ctx: &mut dyn GameContext<Action>, texture: TextureId) {
        let panel_width: f32 =
            HEART_COUNT as f32 * HEART_SIZE + (HEART_COUNT - 1) as f32 * HEART_GAP + 2.0 * PANEL_PADDING;

        ctx.draw_rect(
            Vec2::new(HEART_MARGIN - PANEL_PADDING, HEART_MARGIN - PANEL_PADDING),
            Vec2::new(panel_width, HEART_SIZE + 2.0 * PANEL_PADDING),
            Color::rgb(0.16, 0.17, 0.23),
        );

        for slot in 0..HEART_COUNT {
            let position: Vec2 = Vec2::new(HEART_MARGIN + slot as f32 * (HEART_SIZE + HEART_GAP), HEART_MARGIN);
            let size: Vec2 = Vec2::splat(HEART_SIZE);

            match slot {
                1 => ctx.draw_sprite_tinted(position, size, texture, Color::rgb(0.45, 0.75, 1.0)),
                2 => ctx.draw_sprite_tinted(position, size, texture, Color::WHITE.with_alpha(0.6)),
                3 => ctx.draw_sprite_tinted(position, size, texture, Color::WHITE.with_alpha(0.25)),
                4 => self.draw_beat(ctx, position, size),
                _ => ctx.draw_sprite(position, size, texture),
            }
        }
    }

    /// Draws the frame of the beating heart due now: one region of its sheet,
    /// as a frame of any animation kept with the others in one image is drawn.
    fn draw_beat(&self, ctx: &mut dyn GameContext<Action>, position: Vec2, size: Vec2) {
        let Some(texture) = self.beat_tex.filter(|_: &TextureId| !self.beat.is_empty()) else {
            return;
        };
        let frame: usize = (ctx.elapsed_time() * BEAT_FPS) as usize % self.beat.len();
        ctx.draw_sprite_region(position, size, texture, self.beat[frame], Color::WHITE);
    }
}

impl Game for Sprite {
    type Action = Action;

    fn on_start(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        ctx.input_mut().bind(Action::Exit, KeyCode::Escape.into());
        ctx.input_mut().bind(Action::PanLeft, KeyCode::ArrowLeft.into());
        ctx.input_mut().bind(Action::PanRight, KeyCode::ArrowRight.into());
        ctx.input_mut().bind(Action::PanUp, KeyCode::ArrowUp.into());
        ctx.input_mut().bind(Action::PanDown, KeyCode::ArrowDown.into());
        ctx.input_mut().bind(Action::TurnLeft, KeyCode::KeyQ.into());
        ctx.input_mut().bind(Action::TurnRight, KeyCode::KeyE.into());
        ctx.input_mut().bind(Action::ToggleLayer, KeyCode::KeyL.into());
        ctx.input_mut().bind(Action::ToggleText, KeyCode::KeyT.into());
        ctx.input_mut().bind(Action::ToggleResolution, KeyCode::KeyR.into());
        ctx.input_mut().bind(Action::ToggleLights, KeyCode::KeyB.into());
        log::info!("sprite::on_start");

        self.crate_tex = Some(ctx.load_texture(CRATE_PNG));
        self.heart_tex = Some(ctx.load_texture(HEART_PNG));
        self.beat_tex = Some(ctx.load_texture(HEART_BEAT_PNG));
        self.beat = TextureRegion::grid(TextureRegion::new(0, 0, 16, 16), 4, 2);
        self.font = Some(ctx.load_font(FONT_TTF));
    }

    fn on_update(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        if ctx.input().just_pressed(Action::Exit) {
            ctx.exit();
        }

        self.move_camera(ctx);

        self.rotation += (ctx.delta_time() as f32) * 0.8;
        self.rotation %= std::f32::consts::TAU;
    }

    fn on_render(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        ctx.clear_color(Color::rgb(0.06, 0.07, 0.10));

        if let Some(texture) = self.crate_tex {
            self.draw_cube(ctx, texture);
        }

        if self.lights {
            self.draw_lights(ctx);
        }

        if let Some(texture) = self.heart_tex {
            ctx.set_layer(if self.as_ui { Layer::UI } else { Layer::WORLD });
            self.draw_hearts(ctx, texture);
        }

        if let Some(font) = self.font.filter(|_: &FontId| self.show_text) {
            self.draw_texts(ctx, font);
        }
    }
}

redixel::entry_point!(Sprite::default());
