use std::{ffi::CStr, os::raw::c_char, slice};

#[no_mangle]
pub unsafe extern "C" fn decode_image(
    path: *const c_char,
    width: *mut u32,
    height: *mut u32,
    length: *mut usize,
) -> *mut u8 {
    if path.is_null() || width.is_null() || height.is_null() || length.is_null() {
        return std::ptr::null_mut();
    }

    let path = match CStr::from_ptr(path).to_str() {
        Ok(value) => value,
        Err(_) => return std::ptr::null_mut(),
    };

    let decoded = match image::open(path) {
        Ok(image) => image.to_rgba8(),
        Err(error) => {
            eprintln!("[IMAGE_DLL] Décodage impossible : {error}");
            return std::ptr::null_mut();
        }
    };

    *width = decoded.width();
    *height = decoded.height();

    let mut bgra = Vec::with_capacity(decoded.as_raw().len());
    for pixel in decoded.pixels() {
        // BITMAPINFO en BI_RGB attend B, G, R puis un octet reserve a zero.
        // Il ne faut pas transmettre l'alpha PNG dans cet octet reserve.
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 0]);
    }

    *length = bgra.len();
    let boxed = bgra.into_boxed_slice();
    Box::into_raw(boxed) as *mut u8
}

#[no_mangle]
pub unsafe extern "C" fn free_image_buffer(buffer: *mut u8, length: usize) {
    if !buffer.is_null() {
        let slice = slice::from_raw_parts_mut(buffer, length);
        drop(Box::from_raw(slice));
    }
}
