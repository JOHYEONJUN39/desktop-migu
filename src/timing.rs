// Shared by the voice-envelope baker and the running pet.
pub const FPS: usize = 20;
pub const SAMPLE_RATE: u32 = 48_000;
pub const AUDIO_FRAME: usize = SAMPLE_RATE as usize / FPS;
