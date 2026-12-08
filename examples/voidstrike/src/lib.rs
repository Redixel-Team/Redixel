pub mod arena;
pub mod art;
pub mod audio;
pub mod cards;
pub mod combat;
pub mod common;
pub mod deck;
pub mod effects;
pub mod enemy;
pub mod font;
pub mod game;
pub mod headline;
pub mod hud;
pub mod menu;
pub mod render;
pub mod ship;
pub mod tree;
pub mod upgrade;
pub mod view;
pub mod weapon;
pub mod world;

use game::Voidstrike;

redixel::entry_point!(Voidstrike::new());
