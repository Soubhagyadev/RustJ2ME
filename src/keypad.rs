// MIDP Canvas key codes & game actions (plus Nokia/J2ME standard softkey codes)

pub const KEY_NUM0: i32 = 48;
pub const KEY_NUM1: i32 = 49;
pub const KEY_NUM2: i32 = 50;
pub const KEY_NUM3: i32 = 51;
pub const KEY_NUM4: i32 = 52;
pub const KEY_NUM5: i32 = 53;
pub const KEY_NUM6: i32 = 54;
pub const KEY_NUM7: i32 = 55;
pub const KEY_NUM8: i32 = 56;
pub const KEY_NUM9: i32 = 57;
pub const KEY_STAR: i32 = 42;
pub const KEY_POUND: i32 = 35;

// Standard Nokia / WTK / SonyEricsson navigation & softkey codes
pub const KEY_UP: i32 = -1;
pub const KEY_DOWN: i32 = -2;
pub const KEY_LEFT: i32 = -3;
pub const KEY_RIGHT: i32 = -4;
pub const KEY_FIRE: i32 = -5;
pub const KEY_SOFT_LEFT: i32 = -6;
pub const KEY_SOFT_RIGHT: i32 = -7;
pub const KEY_CLEAR: i32 = -8;

// MIDP Canvas game actions
pub const UP: i32 = 1;
pub const DOWN: i32 = 6;
pub const LEFT: i32 = 2;
pub const RIGHT: i32 = 5;
pub const FIRE: i32 = 8;
pub const GAME_A: i32 = 9;
pub const GAME_B: i32 = 10;
pub const GAME_C: i32 = 11;
pub const GAME_D: i32 = 12;

// GameCanvas bitmasks (1 << gameAction)
pub const UP_PRESSED: i32 = 1 << UP;
pub const DOWN_PRESSED: i32 = 1 << DOWN;
pub const LEFT_PRESSED: i32 = 1 << LEFT;
pub const RIGHT_PRESSED: i32 = 1 << RIGHT;
pub const FIRE_PRESSED: i32 = 1 << FIRE;
pub const GAME_A_PRESSED: i32 = 1 << GAME_A;
pub const GAME_B_PRESSED: i32 = 1 << GAME_B;
pub const GAME_C_PRESSED: i32 = 1 << GAME_C;
pub const GAME_D_PRESSED: i32 = 1 << GAME_D;

pub fn key_code_to_game_action(key_code: i32) -> i32 {
    match key_code {
        KEY_UP | KEY_NUM2 => UP,
        KEY_DOWN | KEY_NUM8 => DOWN,
        KEY_LEFT | KEY_NUM4 => LEFT,
        KEY_RIGHT | KEY_NUM6 => RIGHT,
        KEY_FIRE | KEY_NUM5 => FIRE,
        KEY_NUM1 => GAME_A,
        KEY_NUM3 => GAME_B,
        KEY_NUM7 => GAME_C,
        KEY_NUM9 => GAME_D,
        _ => 0,
    }
}

pub fn game_action_to_key_code(game_action: i32) -> i32 {
    match game_action {
        UP => KEY_UP,
        DOWN => KEY_DOWN,
        LEFT => KEY_LEFT,
        RIGHT => KEY_RIGHT,
        FIRE => KEY_FIRE,
        GAME_A => KEY_NUM1,
        GAME_B => KEY_NUM3,
        GAME_C => KEY_NUM7,
        GAME_D => KEY_NUM9,
        _ => 0,
    }
}

pub fn key_name(key_code: i32) -> &'static str {
    match key_code {
        KEY_UP => "UP",
        KEY_DOWN => "DOWN",
        KEY_LEFT => "LEFT",
        KEY_RIGHT => "RIGHT",
        KEY_FIRE => "SELECT",
        KEY_SOFT_LEFT => "SOFT1",
        KEY_SOFT_RIGHT => "SOFT2",
        KEY_CLEAR => "CLEAR",
        KEY_NUM0 => "0",
        KEY_NUM1 => "1",
        KEY_NUM2 => "2",
        KEY_NUM3 => "3",
        KEY_NUM4 => "4",
        KEY_NUM5 => "5",
        KEY_NUM6 => "6",
        KEY_NUM7 => "7",
        KEY_NUM8 => "8",
        KEY_NUM9 => "9",
        KEY_STAR => "*",
        KEY_POUND => "#",
        _ => "UNKNOWN",
    }
}

#[derive(Debug, Default, Clone)]
pub struct KeyState {
    /// Currently pressed bitmask for GameCanvas
    pub held_mask: i32,
    /// Latched bitmask since last getKeyStates() call
    pub latched_mask: i32,
}

impl KeyState {
    pub fn on_key_pressed(&mut self, key_code: i32) {
        let action = key_code_to_game_action(key_code);
        if action > 0 && action < 31 {
            let bit = 1 << action;
            self.held_mask |= bit;
            self.latched_mask |= bit;
        }
    }

    pub fn on_key_released(&mut self, key_code: i32) {
        let action = key_code_to_game_action(key_code);
        if action > 0 && action < 31 {
            let bit = 1 << action;
            self.held_mask &= !bit;
        }
    }

    pub fn poll_game_canvas_states(&mut self) -> i32 {
        let res = self.held_mask | self.latched_mask;
        self.latched_mask = 0;
        res
    }
}
