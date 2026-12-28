# RE — Mapa de streams del DAT 7.30 (FWUP0027.DAT)

VERIFICADO contra `catalog/firmware/xh2s/7.30/firmware.json` + `flash.generated.json`. Solo lectura.

## Clave estructural
- La imagen flash arranca en **DAT offset 628 (0x274)** y está **XOR 0xFF**: `dat_offset = flash_offset + 0x274`.
- La tabla de descriptores de componentes (flash 0x1a0000, VA 0x13e0000, stride 0x40, flash-offset en word #10)
  da VA/size/flash de cada componente; cada size coincide con la longitud del stream decodificado.

## Streams (exactamente 4 method4 = XOR 0xFF + LZ, page 0x4000)
| Stream | Flash off | Rol | VA base | Notas |
|---|---|---|---|---|
| stream_00 | 0x300000 | **OS** | 0x1421000 | lógica de ajustes + jump tables compiladas |
| stream_01 | 0x840000 | **app** (siempre residente) | 0x2cca000 | develop/recbf, AF, display |
| stream_02 | 0xf20000 | **lazy-app** (overlay bajo demanda, ~4.5 MB AArch64) | asignada al cargar | **candidato** para código de movie/display diferido |
| stream_03 | 0x24a0000 | **id1** — contenedor de recursos **GVFF** (4334 records) | — | solo si un mod añade assets on-screen |

## Otras regiones (no method4)
- **Kernel ThreadX** (flash 0x60000) — infraestructura; posible hogar del consumidor del readout de shutter.
- **Boot-setup stage** — infraestructura.
- **FDL Font** (stream_04/idx2) — glyphs; solo si un mod añade etiquetas/legendas (p.ej. leyenda de false color).

## Consecuencia (confirma hallazgo previo)
**No** hay "tablas de propiedades" en un stream aparte: los ajustes son jump tables compiladas en stream_00.
Los streams extra son kernel, overlay de código lazy, y recursos (GVFF + fuentes).

## Salidas decodificadas (en el contenedor, fuera del repo)
`/home/user/fuji/fw730_streams/{stream_02_lazyapp.bin, stream_03_id1.bin, stream_04_idx2.bin, stream_kernel.bin, bootsetup_stage.bin}`

## Objetivos para el mod
- Código de comportamiento: **stream_01** (app) y **stream_00** (OS).
- Siguiente a desensamblar: **lazy-app (stream_02)** — hogar plausible de features de movie/display ausentes del app residente.
