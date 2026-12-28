//! Decoder code runs on files people made, and some files make it panic: rodio 0.23 on symphonia 0.5.5
//! divides by zero on an mp3 that ends inside its first frames (a download or a copy that was cut off).
//! Such a panic means "this file does not play". It must not end the sound thread, and in the output's
//! callback it would end the whole process (a panic cannot unwind out of it).

use std::panic::{AssertUnwindSafe, catch_unwind};

/// Run `f`; a panic comes back as its text. What `f` worked on is not used again after a panic (the
/// callers drop it), so its state does not matter.
pub fn guarded<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|p| {
        let text = p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned());
        format!("panic: {}", text.as_deref().unwrap_or("no text"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_comes_back_as_its_text() {
        assert_eq!(guarded(|| 3), Ok(3));
        assert_eq!(
            guarded::<()>(|| panic!("no luck")),
            Err("panic: no luck".to_string())
        );
        let n = 7;
        assert_eq!(
            guarded::<()>(|| panic!("no luck {n}")),
            Err("panic: no luck 7".to_string())
        );
        assert_eq!(
            guarded::<()>(|| std::panic::panic_any(5u8)),
            Err("panic: no text".to_string())
        );
    }
}
