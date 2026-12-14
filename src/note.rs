use crate::constants::{A4_HZ, A4_MIDI, NOTE_NAMES, SEMITONES_PER_OCTAVE};

/// Nota mais próxima de `hz`.
pub fn name(hz: f32) -> String {
    let midi = (SEMITONES_PER_OCTAVE * (hz / A4_HZ).log2()).round() as i32 + A4_MIDI;
    format!("{}{}", NOTE_NAMES[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_notes() {
        assert_eq!(name(440.0), "A4");
        assert_eq!(name(261.63), "C4");
        assert_eq!(name(27.5), "A0");
        assert_eq!(name(16.35), "C0");
    }
}
