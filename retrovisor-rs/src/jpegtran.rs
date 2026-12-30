//! Transformaciones JPEG sin pérdida (rotar/voltear/optimizar) mediante MozJPEG + transupp.c.

use std::os::raw::{c_int, c_uchar, c_ulong};

extern "C" {
    fn rv_jpeg_transform(
        input: *const c_uchar,
        in_len: c_ulong,
        op: c_int,
        progressive: c_int,
        trim: c_int,
        out: *mut *mut c_uchar,
        out_len: *mut c_ulong,
    ) -> c_int;
    fn rv_free(p: *mut c_uchar);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    None = 0,
    Rot90 = 1,
    Rot180 = 2,
    Rot270 = 3,
    FlipH = 4,
    FlipV = 5,
}

/// Aplica la transformación sobre los bytes de un JPEG. Devuelve el JPEG nuevo.
pub fn transform(data: &[u8], op: Op, progressive: bool) -> Option<Vec<u8>> {
    let mut out: *mut c_uchar = std::ptr::null_mut();
    let mut out_len: c_ulong = 0;
    let r = unsafe {
        rv_jpeg_transform(
            data.as_ptr(),
            data.len() as c_ulong,
            op as c_int,
            progressive as c_int,
            (op == Op::None) as c_int,
            &mut out,
            &mut out_len,
        )
    };
    if r != 0 && r != 2 {
        // 2 = la transformación no puede ser exacta (se recodificará); el resto son errores
        crate::imaging::log_error(&format!("transformación JPEG sin pérdida: código {r}"));
    }
    if r != 0 || out.is_null() || out_len == 0 {
        if !out.is_null() {
            unsafe { rv_free(out) };
        }
        return None;
    }
    let v = unsafe { std::slice::from_raw_parts(out, out_len as usize).to_vec() };
    unsafe { rv_free(out) };
    Some(v)
}
