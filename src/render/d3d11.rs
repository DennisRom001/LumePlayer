//! Ventana de Direct3D 11: mpv dibuja en el búfer trasero y encima va la textura de iced.

use std::ffi::c_void;
use windows::{
    core::{s, Interface, Result, PCSTR},
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::{
                Fxc::D3DCompile, ID3DBlob, D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE,
                D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_11_1, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            },
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
};

const SHADER: &str = "
Texture2D t : register(t0);
SamplerState s : register(s0);
struct V { float4 p : SV_Position; float2 uv : TEXCOORD0; };
V vs(uint i : SV_VertexID) {
    V v;
    v.uv = float2(i & 1, i >> 1);
    v.p = float4(v.uv.x * 2 - 1, 1 - v.uv.y * 2, 0, 1);
    return v;
}
float4 ps(V v) : SV_Target { return t.Sample(s, v.uv); }
";

struct Layer {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    size: (u32, u32),
}

/// Lo que no depende de la ventana, para prepararlo en otro hilo mientras se crea.
pub struct Device {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    blend: ID3D11BlendState,
}

pub struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    target: Option<(ID3D11Texture2D, ID3D11RenderTargetView)>,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    blend: ID3D11BlendState,
    layer: Option<Layer>,
    size: (u32, u32),
}

impl Device {
    pub fn new() -> Result<Self> {
        // Sin tarjeta compatible se usa WARP, el dibujado por CPU de Windows.
        let (device, context) = create_device(D3D_DRIVER_TYPE_HARDWARE)
            .or_else(|_| create_device(D3D_DRIVER_TYPE_WARP))?;
        // SAFETY: descriptores y punteros de salida válidos.
        unsafe {
            let (mut vertex, mut pixel, mut sampler, mut blend) = (None, None, None, None);
            device.CreateVertexShader(
                bytes(&compile(s!("vs"), s!("vs_4_0"))?),
                None,
                Some(&mut vertex),
            )?;
            device.CreatePixelShader(
                bytes(&compile(s!("ps"), s!("ps_4_0"))?),
                None,
                Some(&mut pixel),
            )?;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_POINT,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            // iced entrega el color ya multiplicado por su transparencia.
            let mut blending = D3D11_BLEND_DESC::default();
            blending.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&blending, Some(&mut blend))?;

            Ok(Self {
                device,
                context,
                vertex: vertex.expect("vertex shader"),
                pixel: pixel.expect("pixel shader"),
                sampler: sampler.expect("sampler"),
                blend: blend.expect("blend"),
            })
        }
    }
}

impl Gpu {
    pub fn new(parts: Device, window: isize, size: (u32, u32)) -> Result<Self> {
        let size = (size.0.max(1), size.1.max(1));
        let Device {
            device,
            context,
            vertex,
            pixel,
            sampler,
            blend,
        } = parts;

        // SAFETY: descriptores válidos; la ventana vive más que `Gpu`.
        unsafe {
            let adapter = device.cast::<IDXGIDevice>()?.GetAdapter()?;
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            let hwnd = HWND(window as *mut c_void);
            let chain = factory.CreateSwapChainForHwnd(
                &device,
                hwnd,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Width: size.0,
                    Height: size.1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_NONE,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    ..Default::default()
                },
                None,
                None,
            )?;
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;

            Ok(Self {
                device,
                context,
                chain,
                target: None,
                vertex,
                pixel,
                sampler,
                blend,
                layer: None,
                size,
            })
        }
    }

    pub fn device_ptr(&self) -> *mut c_void {
        self.device.as_raw()
    }

    pub fn resize(&mut self, size: (u32, u32)) -> Result<()> {
        if size == self.size || size.0 == 0 || size.1 == 0 {
            return Ok(());
        }
        self.target = None;
        // SAFETY: se sueltan antes todas las referencias a los búferes.
        unsafe {
            self.context.ClearState();
            self.chain.ResizeBuffers(
                0,
                size.0,
                size.1,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
        }
        self.size = size;
        Ok(())
    }

    pub fn target_ptr(&mut self) -> Result<*mut c_void> {
        Ok(self.target()?.0.as_raw())
    }

    fn target(&mut self) -> Result<(ID3D11Texture2D, ID3D11RenderTargetView)> {
        if self.target.is_none() {
            // SAFETY: con FLIP_DISCARD, el búfer 0 es siempre el que toca dibujar.
            unsafe {
                let texture: ID3D11Texture2D = self.chain.GetBuffer(0)?;
                let mut view = None;
                self.device
                    .CreateRenderTargetView(&texture, None, Some(&mut view))?;
                self.target = Some((texture, view.expect("vista")));
            }
        }
        Ok(self.target.clone().expect("destino"))
    }

    pub fn clear(&mut self, color: [f32; 4]) -> Result<()> {
        let (_, view) = self.target()?;
        // SAFETY: vista válida.
        unsafe { self.context.ClearRenderTargetView(&view, &color) };
        Ok(())
    }

    pub fn upload(&mut self, pixels: &[u8], size: (u32, u32)) -> Result<()> {
        // También en release: una textura mayor que `pixels` leería memoria ajena.
        assert_eq!(pixels.len(), size.0 as usize * size.1 as usize * 4);
        // SAFETY: `pixels` cubre la textura entera.
        unsafe {
            if self.layer.as_ref().is_none_or(|l| l.size != size) {
                let (mut texture, mut view) = (None, None);
                self.device.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: size.0,
                        Height: size.1,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut texture),
                )?;
                let texture: ID3D11Texture2D = texture.expect("textura");
                self.device
                    .CreateShaderResourceView(&texture, None, Some(&mut view))?;
                self.layer = Some(Layer {
                    texture,
                    view: view.expect("vista"),
                    size,
                });
            }
            let layer = self.layer.as_ref().expect("capa");
            self.context.UpdateSubresource(
                &layer.texture,
                0,
                None,
                pixels.as_ptr().cast(),
                size.0 * 4,
                0,
            );
        }
        Ok(())
    }

    pub fn draw_layer(&mut self) -> Result<()> {
        let (_, view) = self.target()?;
        let Some(layer) = &self.layer else {
            return Ok(());
        };
        let c = &self.context;
        // SAFETY: mpv no restaura el estado, así que se fija todo lo que se usa.
        unsafe {
            c.ClearState();
            c.OMSetRenderTargets(Some(&[Some(view)]), None);
            c.OMSetBlendState(&self.blend, None, u32::MAX);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: self.size.1 as f32 - layer.size.1 as f32,
                Width: layer.size.0 as f32,
                Height: layer.size.1 as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.VSSetShader(&self.vertex, None);
            c.PSSetShader(&self.pixel, None);
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(layer.view.clone())]));
            c.Draw(4, 0);
            c.ClearState();
        }
        Ok(())
    }

    pub fn present(&mut self) -> Result<()> {
        // SAFETY: cadena válida.
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)).ok() }
    }
}

fn create_device(kind: D3D_DRIVER_TYPE) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    // SAFETY: punteros de salida válidos.
    unsafe {
        D3D11CreateDevice(
            None,
            kind,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            Some(&[
                D3D_FEATURE_LEVEL_11_1,
                D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_10_1,
            ]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
    }
    Ok((device.expect("dispositivo"), context.expect("contexto")))
}

fn compile(entry: PCSTR, profile: PCSTR) -> Result<ID3DBlob> {
    let mut code = None;
    // SAFETY: el código fuente es una constante.
    unsafe {
        D3DCompile(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            None,
            None,
            None,
            entry,
            profile,
            0,
            0,
            &mut code,
            None,
        )?;
    }
    Ok(code.expect("shader"))
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: el bloque vive mientras se usa el resultado.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}
