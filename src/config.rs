pub const ALPHABET_SIZE: usize = 26;
pub const FIRST_LETTER: u8 = b'a';
pub const SYMBOL_COUNT: usize = ALPHABET_SIZE + 1;
pub const STATE_COUNT: usize = ALPHABET_SIZE + 1;

pub const MODEL_FORMAT_VERSION: u32 = 1;
pub const MODEL_FILE_START_KEY: &str = "start";
pub const MODEL_FILE_END_KEY: &str = "end";
pub const MODEL_FILE_INDENT: &[u8] = b"    ";
