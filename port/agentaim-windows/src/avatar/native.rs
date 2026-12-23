use super::{normalize, Avatar, ALPHA_THRESHOLD, SIDE};
use std::mem::size_of;
use std::ptr::null_mut;
use std::slice;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::{
    BitmapData, GdipBitmapLockBits, GdipBitmapUnlockBits, GdipCreateBitmapFromFile,
    GdipDisposeImage, GdipGetImageHeight, GdipGetImageWidth, GdipGetPropertyItem,
    GdipGetPropertyItemSize, GdipImageRotateFlip, GdiplusShutdown, GdiplusStartup,
    GdiplusStartupInput, GpBitmap, ImageLockModeRead, PropertyItem, Rect, Rotate180FlipNone,
    Rotate180FlipX, Rotate270FlipNone, Rotate270FlipX, Rotate90FlipNone, Rotate90FlipX,
    RotateNoneFlipX,
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

// GDI+ PixelFormat32bppARGB uses BGRA in little-endian memory.
const PIXEL_FORMAT_32_BPP_ARGB: i32 = 0x0026_200a;
const MAX_DIMENSION: u32 = 8192;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
// The training overlay's color key, represented in DIB BGR byte order.
const TRANSPARENT_BGR: [u8; 3] = [3, 2, 1];
const COLOR_KEY: u32 = 0x0003_0201;

struct GdiPlus(usize);

impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) };
    }
}

struct Bitmap(*mut GpBitmap);

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.0.cast()) };
    }
}

unsafe fn import_file(path: &[u16]) -> Result<Avatar, String> {
    let invalid_image = || "Could not read the image.".to_owned();
    let mut token = 0;
    let options = GdiplusStartupInput {
        GdiplusVersion: 1,
        SuppressExternalCodecs: 1,
        ..Default::default()
    };
    if GdiplusStartup(&mut token, &options, null_mut()) != 0 {
        return Err(invalid_image());
    }
    let _session = GdiPlus(token);
    let mut raw_bitmap = null_mut();
    if GdipCreateBitmapFromFile(path.as_ptr(), &mut raw_bitmap) != 0 || raw_bitmap.is_null() {
        return Err(invalid_image());
    }
    let bitmap = Bitmap(raw_bitmap);
    let (mut width, mut height) = (0, 0);
    if GdipGetImageWidth(bitmap.0.cast(), &mut width) != 0
        || GdipGetImageHeight(bitmap.0.cast(), &mut height) != 0
        || width == 0
        || height == 0
    {
        return Err(invalid_image());
    }
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(
            "Image too large (maximum side 8192 pixels, maximum total 16,777,216 pixels)."
                .to_owned(),
        );
    }
    orient_image(&bitmap)?;
    if GdipGetImageWidth(bitmap.0.cast(), &mut width) != 0
        || GdipGetImageHeight(bitmap.0.cast(), &mut height) != 0
    {
        return Err(invalid_image());
    }
    let rect = Rect {
        X: 0,
        Y: 0,
        Width: width as i32,
        Height: height as i32,
    };
    let mut data = BitmapData::default();
    if GdipBitmapLockBits(
        bitmap.0,
        &rect,
        ImageLockModeRead as u32,
        PIXEL_FORMAT_32_BPP_ARGB,
        &mut data,
    ) != 0
    {
        return Err(invalid_image());
    }
    let mut pixels = Vec::new();
    if !data.Scan0.is_null()
        && data.Width == width
        && data.Height == height
        && data.Stride.unsigned_abs() >= width * 4
    {
        pixels.reserve_exact((width * height) as usize);
        // A negative stride is valid; Scan0 identifies the first logical row.
        for y in 0..height {
            let row = data
                .Scan0
                .cast::<u8>()
                .offset(y as isize * data.Stride as isize)
                .cast::<[u8; 4]>();
            pixels.extend_from_slice(slice::from_raw_parts(row, width as usize));
        }
    }
    if GdipBitmapUnlockBits(bitmap.0, &mut data) != 0 || pixels.is_empty() {
        return Err(invalid_image());
    }
    normalize(&pixels, width as usize, height as usize)
        .ok_or_else(|| "The image has no sufficiently opaque area.".to_owned())
}

unsafe fn orient_image(bitmap: &Bitmap) -> Result<(), String> {
    const ORIENTATION: u32 = 0x0112;
    let mut size = 0;
    // The orientation property consists of a PropertyItem and a two-byte value.
    let mut buffer = [0usize; 16];
    if GdipGetPropertyItemSize(bitmap.0.cast(), ORIENTATION, &mut size) != 0
        || size as usize > size_of::<[usize; 16]>()
        || (size as usize) < size_of::<PropertyItem>() + 2
    {
        return Ok(());
    }
    let property = buffer.as_mut_ptr().cast::<PropertyItem>();
    if GdipGetPropertyItem(bitmap.0.cast(), ORIENTATION, size, property) != 0
        || (*property).length != 2
        || (*property).value.is_null()
    {
        return Ok(());
    }
    let orientation = (*property).value.cast::<u16>().read_unaligned();
    let transform = match orientation {
        2 => RotateNoneFlipX,
        3 => Rotate180FlipNone,
        4 => Rotate180FlipX,
        5 => Rotate90FlipX,
        6 => Rotate90FlipNone,
        7 => Rotate270FlipX,
        8 => Rotate270FlipNone,
        _ => return Ok(()),
    };
    if GdipImageRotateFlip(bitmap.0.cast(), transform) == 0 {
        Ok(())
    } else {
        Err("Could not read the image orientation.".to_owned())
    }
}

impl Avatar {
    /// Open a native file dialog. Cancellation succeeds with None.
    ///
    /// # Safety
    /// `owner` must be null or a valid HWND owned by the calling UI thread.
    pub unsafe fn choose(owner: HWND) -> Result<Option<Self>, String> {
        let mut filename = vec![0u16; 32768];
        let filter: Vec<u16> = "Images (*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.ico)\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.ico\0All files\0*.*\0\0".encode_utf16().collect();
        let title: Vec<u16> = "Choose avatar target image\0".encode_utf16().collect();
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: filter.as_ptr(),
            nFilterIndex: 1,
            lpstrFile: filename.as_mut_ptr(),
            nMaxFile: filename.len() as u32,
            lpstrTitle: title.as_ptr(),
            Flags: OFN_FILEMUSTEXIST
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_DONTADDTORECENT
                | OFN_EXPLORER,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut dialog) == 0 {
            let code = CommDlgExtendedError();
            return if code == 0 {
                Ok(None)
            } else {
                Err(format!("Could not open the file dialog ({code})."))
            };
        }
        import_file(&filename).map(Some)
    }

    /// Paint the cached color-key bitmap, preserving the underlying surface at transparent pixels.
    ///
    /// # Safety
    /// `dc` must be a valid display-compatible HDC available to the calling UI thread.
    pub unsafe fn draw(&self, dc: HDC, x: i32, y: i32, radius: i32) {
        if radius <= 0 {
            return;
        }
        let Some(size) = radius.checked_mul(2) else {
            return;
        };
        if self.cache.get().is_none() {
            if let Some(bitmap) = CachedBitmap::create(dc, &self.pixels) {
                let _ = self.cache.set(bitmap);
            }
        }
        if let Some(bitmap) = self.cache.get() {
            GdiTransparentBlt(
                dc,
                x - radius,
                y - radius,
                size,
                size,
                bitmap.dc,
                0,
                0,
                SIDE as i32,
                SIDE as i32,
                COLOR_KEY,
            );
        }
    }
}

/// One UI-thread-owned DC and normalized 32-bit color-key DIB per avatar.
#[derive(Debug)]
pub(super) struct CachedBitmap {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

impl CachedBitmap {
    unsafe fn create(dc: HDC, pixels: &[[u8; 4]]) -> Option<Self> {
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = SIDE as i32;
        info.bmiHeader.biHeight = -(SIDE as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let memory = CreateCompatibleDC(dc);
        if memory.is_null() {
            return None;
        }
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(memory, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(memory);
            return None;
        }
        let previous = SelectObject(memory, bitmap);
        if previous.is_null() {
            DeleteObject(bitmap);
            DeleteDC(memory);
            return None;
        }
        let output = slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), SIDE * SIDE);
        for (dest, source) in output.iter_mut().zip(pixels) {
            if source[3] < ALPHA_THRESHOLD {
                *dest = [
                    TRANSPARENT_BGR[0],
                    TRANSPARENT_BGR[1],
                    TRANSPARENT_BGR[2],
                    0,
                ];
            } else {
                *dest = [source[0], source[1], source[2], 255];
                // Prevent visible avatar pixels from turning into holes in the overlay.
                if dest[..3] == TRANSPARENT_BGR {
                    dest[0] = 4;
                }
            }
        }
        Some(Self {
            dc: memory,
            bitmap,
            previous,
        })
    }
}

impl Drop for CachedBitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[test]
    fn composite_preserves_transparency_and_avoids_overlay_key() {
        let mut pixels = vec![[0; 4]; SIDE * SIDE];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            *pixel = match (index / SIDE < SIDE / 2, index % SIDE < SIDE / 2) {
                (true, true) => [3, 2, 1, 255],
                (true, false) => [100, 100, 100, 127],
                (false, true) => [100, 80, 60, 128],
                (false, false) => [0; 4],
            };
        }
        let avatar = Avatar::from_pixels(pixels).unwrap();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 2;
            info.bmiHeader.biHeight = -2;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null() && !bits.is_null());
            let old = SelectObject(dc, bitmap);
            let output = bits.cast::<[[u8; 4]; 4]>();
            output.write([[3, 2, 1, 0], [3, 2, 1, 0], [20, 20, 20, 0], [20, 20, 20, 0]]);
            avatar.draw(dc, 1, 1, 1);
            let cached_dc = avatar.cache.get().unwrap().dc;
            avatar.clone().draw(dc, 1, 1, 1);
            assert_eq!(avatar.cache.get().unwrap().dc, cached_dc);
            GdiFlush();
            let result = output.read();
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            assert_eq!(&result[0][..3], &[4, 2, 1]);
            assert_eq!(&result[1][..3], &[3, 2, 1]);
            assert_eq!(&result[2][..3], &[100, 80, 60]);
            assert_eq!(&result[3][..3], &[20, 20, 20]);
        }
    }

    #[test]
    fn imports_native_bitmap() {
        // A valid 2 × 2 24-bit BMP with red upper row and blue lower row.
        let mut bmp = vec![0u8; 70];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[2..6].copy_from_slice(&70u32.to_le_bytes());
        bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&2i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&2i32.to_le_bytes());
        bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        bmp[54..60].copy_from_slice(&[255, 0, 0, 255, 0, 0]);
        bmp[62..68].copy_from_slice(&[0, 0, 255, 0, 0, 255]);
        let path =
            std::env::temp_dir().join(format!("agentaim-test-avatar-{}.bmp", std::process::id()));
        std::fs::write(&path, bmp).unwrap();
        let filename: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let result = unsafe { import_file(&filename) };
        std::fs::remove_file(&path).unwrap();
        let avatar = result.unwrap();
        assert_eq!(avatar.pixels[32 * SIDE + 128], [0, 0, 255, 255]);
        assert_eq!(avatar.pixels[224 * SIDE + 128], [255, 0, 0, 255]);
        assert_eq!(avatar.pixels[0], [0; 4]);
    }
}
