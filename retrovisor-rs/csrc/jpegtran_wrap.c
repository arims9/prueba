/* Transformaciones JPEG sin pérdida (rotar, voltear, optimizar) con la
 * biblioteca MozJPEG enlazada estáticamente. Basado en el uso documentado
 * de transupp.h (como hace jpegtran). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "jpeglib.h"
#include "transupp.h"

struct rv_err { struct jpeg_error_mgr pub; jmp_buf jb; };

static void rv_error_exit(j_common_ptr cinfo) {
    struct rv_err *e = (struct rv_err *)cinfo->err;
    longjmp(e->jb, 1);
}
static void rv_output_message(j_common_ptr cinfo) { (void)cinfo; }

/* op: 0 nada (solo recomprimir), 1 rot90, 2 rot180, 3 rot270, 4 flip H, 5 flip V,
 *     6 transpose, 7 transverse.
 * progressive: 1 = salida progresiva (lo que hace MozJPEG por defecto).
 * Devuelve 0 si todo fue bien; *out se libera con rv_free. */
int rv_jpeg_transform(const unsigned char *in, unsigned long in_len, int op, int progressive,
                      int trim, unsigned char **out, unsigned long *out_len) {
    struct jpeg_decompress_struct src;
    struct jpeg_compress_struct dst;
    struct rv_err jsrcerr, jdsterr;
    jpeg_transform_info info;
    jvirt_barray_ptr *src_coef, *dst_coef;
    unsigned char *obuf = NULL;
    unsigned long olen = 0;

    memset(&info, 0, sizeof info);
    switch (op) {
        case 1: info.transform = JXFORM_ROT_90; break;
        case 2: info.transform = JXFORM_ROT_180; break;
        case 3: info.transform = JXFORM_ROT_270; break;
        case 4: info.transform = JXFORM_FLIP_H; break;
        case 5: info.transform = JXFORM_FLIP_V; break;
        case 6: info.transform = JXFORM_TRANSPOSE; break;
        case 7: info.transform = JXFORM_TRANSVERSE; break;
        default: info.transform = JXFORM_NONE; break;
    }
    info.trim = trim ? TRUE : FALSE;
    /* sin recorte: exigir transformación perfecta (si no, se avisa con error y
       el programa recodifica conservando las dimensiones) */
    info.perfect = trim ? FALSE : TRUE;
    info.force_grayscale = FALSE;
    info.crop = FALSE;

    src.err = jpeg_std_error(&jsrcerr.pub);
    jsrcerr.pub.error_exit = rv_error_exit;
    jsrcerr.pub.output_message = rv_output_message;
    dst.err = jpeg_std_error(&jdsterr.pub);
    jdsterr.pub.error_exit = rv_error_exit;
    jdsterr.pub.output_message = rv_output_message;

    jpeg_create_decompress(&src);
    jpeg_create_compress(&dst);
    if (setjmp(jsrcerr.jb) || setjmp(jdsterr.jb)) {
        jpeg_destroy_compress(&dst);
        jpeg_destroy_decompress(&src);
        if (obuf) free(obuf);
        return 1;
    }

    jpeg_mem_src(&src, in, in_len);
    jcopy_markers_setup(&src, JCOPYOPT_ALL);
    jpeg_read_header(&src, TRUE);
    if (!jtransform_request_workspace(&src, &info)) {
        jpeg_destroy_compress(&dst);
        jpeg_destroy_decompress(&src);
        return 2;
    }
    src_coef = jpeg_read_coefficients(&src);
    jpeg_copy_critical_parameters(&src, &dst);
    dst_coef = jtransform_adjust_parameters(&src, &dst, src_coef, &info);
    dst.optimize_coding = TRUE;
    if (progressive)
        jpeg_simple_progression(&dst);
    jpeg_mem_dest(&dst, &obuf, &olen);
    jpeg_write_coefficients(&dst, dst_coef);
    jcopy_markers_execute(&src, &dst, JCOPYOPT_ALL);
    jtransform_execute_transform(&src, &dst, src_coef, &info);
    jpeg_finish_compress(&dst);
    jpeg_destroy_compress(&dst);
    jpeg_finish_decompress(&src);
    jpeg_destroy_decompress(&src);
    *out = obuf;
    *out_len = olen;
    return 0;
}

void rv_free(unsigned char *p) { free(p); }
