//! Reads the largest image out of an `.ico` file. The window needs it as a PNG.

/// Length of the header of an `.ico` file and of each entry of its directory.
const HEADER: usize = 6;
const ENTRY: usize = 16;

/// The bytes of the image with an edge length of 256 pixels, which `.ico` files store as PNG.
/// `None` if the file has none.
pub fn largest_image(ico: &[u8]) -> Option<&[u8]> {
    let count = usize::from(u16::from_le_bytes([*ico.get(4)?, *ico.get(5)?]));
    let directory = ico.get(HEADER..HEADER + ENTRY * count)?;
    // A width of 0 stands for 256.
    let entry = directory
        .as_chunks::<ENTRY>()
        .0
        .iter()
        .find(|entry| entry[0] == 0)?;
    let length = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
    let start = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
    ico.get(start..start.checked_add(length)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_of_gesto_has_a_large_png() {
        let ico = include_bytes!("../../gesto/icons/gesto.ico");

        let image = largest_image(ico).expect("a large image");

        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn broken_files_give_nothing() {
        assert_eq!(largest_image(&[]), None);
        assert_eq!(largest_image(&[0, 0, 1, 0, 1, 0]), None);
        // One entry whose image lies behind the end of the file.
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend([0; 8]);
        ico.extend(100_u32.to_le_bytes());
        ico.extend(22_u32.to_le_bytes());
        assert_eq!(largest_image(&ico), None);
    }
}
