//! Contexto de dibujo de mpv. Solo se usa desde el hilo de la ventana.

use crate::mpv::{ffi::*, Player};
use std::{
    ffi::{c_int, c_void},
    ptr,
};

type Wake = Box<dyn Fn() + Send + Sync>;

pub struct Video {
    api: &'static Api,
    context: *mut RenderContext,
    /// Dirección estable: mpv guarda un puntero a ella.
    wake: *mut Wake,
}

extern "C" fn on_update(data: *mut c_void) {
    // SAFETY: `data` es el `Wake` de `Video`, que vive más que el contexto.
    unsafe { (*data.cast::<Wake>())() }
}

impl Video {
    /// `device` es el `ID3D11Device` de la ventana.
    pub fn new(player: &Player, mut device: *mut c_void, wake: Wake) -> Result<Self, &'static str> {
        let api = player.api();
        let mut context = ptr::null_mut();
        let mut params = [
            RenderParam {
                kind: PARAM_API_TYPE,
                data: c"d3d11".as_ptr().cast_mut().cast(),
            },
            // `mpv_d3d11_init_params` solo contiene el puntero al dispositivo.
            RenderParam::new(PARAM_D3D11_INIT_PARAMS, &mut device),
            RenderParam::END,
        ];
        // SAFETY: los parámetros viven durante la llamada; mpv retiene el dispositivo.
        unsafe {
            if (api.render_context_create)(&mut context, player.handle(), params.as_mut_ptr()) < 0 {
                return Err("mpv no pudo usar Direct3D 11");
            }
            let wake = Box::into_raw(Box::new(wake));
            (api.render_context_set_update_callback)(context, Some(on_update), wake.cast());
            Ok(Self { api, context, wake })
        }
    }

    /// Indica si hay un fotograma por dibujar. Hay que llamarla tras cada aviso.
    pub fn update(&mut self) -> bool {
        // SAFETY: contexto válido y siempre en el mismo hilo.
        unsafe { (self.api.render_context_update)(self.context) & UPDATE_FRAME != 0 }
    }

    /// Si lo siguiente es un fotograma nuevo del video, y no un redibujado.
    pub fn has_new_frame(&mut self) -> bool {
        let mut info = RenderFrameInfo::default();
        // SAFETY: `info` vive durante la llamada.
        unsafe {
            (self.api.render_context_get_info)(
                self.context,
                RenderParam::new(PARAM_NEXT_FRAME_INFO, &mut info),
            );
        }
        info.flags & (FRAME_INFO_PRESENT | FRAME_INFO_REDRAW) == FRAME_INFO_PRESENT
    }

    /// `texture` es el `ID3D11Texture2D` de destino.
    pub fn render(&mut self, mut texture: *mut c_void) {
        self.call(RenderParam::new(PARAM_D3D11_FBO, &mut texture));
    }

    /// Consume el fotograma sin dibujarlo: mpv se bloquearía si nadie lo recoge.
    pub fn skip(&mut self) {
        let mut yes: c_int = 1;
        self.call(RenderParam::new(PARAM_SKIP_RENDERING, &mut yes));
    }

    fn call(&mut self, param: RenderParam) {
        let mut params = [param, RenderParam::END];
        // SAFETY: el dato de `param` vive en quien llama.
        unsafe {
            (self.api.render_context_render)(self.context, params.as_mut_ptr());
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        // SAFETY: tras liberar el contexto, mpv ya no usa `wake`.
        unsafe {
            (self.api.render_context_set_update_callback)(self.context, None, ptr::null_mut());
            (self.api.render_context_free)(self.context);
            drop(Box::from_raw(self.wake));
        }
    }
}
