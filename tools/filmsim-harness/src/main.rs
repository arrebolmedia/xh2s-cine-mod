//! filmsim-harness — "toma una foto" en el modelo de color del emulador
//! openfugaku (justjake/fujimod) y compara una film simulation BASE (PROVIA)
//! contra la NUESTRA, sin cámara y sin bootear firmware.
//!
//! Flujo (todo PURO, sin I/O de hardware):
//!   1. Carga una foto real (paisaje/retrato) como escena sRGB.
//!   2. "Toma la foto": re-mosaica la escena al patrón X-Trans con la MISMA
//!      función del emulador (`xtrans::mosaic_line_cfa` + `Response::mosaic_lut`)
//!      y arma un `xtrans::Raw`. Es la vía fiel: cada sitio del sensor conserva
//!      solo su canal R/G/B según el CFA X-Trans (re-mosaico, no captura de un
//!      sensor físico).
//!   3. Construye la `ColourPath` BASE = plantilla PROVIA (bandas de luma del
//!      firmware, imaging_colour.rs:59-73) + matriz YCbCr BT.601.
//!   4. Construye NUESTRA sim: BASE + más saturación (matriz de croma 0x5234) +
//!      curva de tono con más contraste; y una variante con LUT 3D teal-orange.
//!   5. Revela cada una con `develop_422_line` -> YCbCr 4:2:2 -> RGB -> PNG.
//!
//! Salidas: out/foto_base.png, out/foto_custom_sat_curve.png,
//!          out/foto_custom_lut.png  (misma foto, distinta sim).
//!
//! LÍMITE: este harness valida COLOR (demosaico, matrices, curvas, croma,
//! bandas de luma, LUT 3D). NO modela grano, reducción de ruido, sharpening ni
//! Clarity.

use fujimod_emulator_imaging::xtrans;
use fujimod_emulator_xp5_imaging::imaging::colour::{self, ColourPath, FilmLut, POINTS};

use std::collections::BTreeMap;
use std::path::PathBuf;

// ---- Offsets de registro RIFP (desde 0xffd02000), verificados en el crate ----
const GAINS: u64 = 0x4168;
const SWITCHES: u64 = 0x4200; // bit8 matriz de color, bit16 curvas de tono
const STEPS: u64 = 0x421c;
const CURVES: [u64; 3] = [0x4224, 0x4264, 0x42a4];
const YCBCR: u64 = 0x5200;
const YC_SWITCHES: u64 = 0x5100; // bit4 matriz de croma
const CHROMA: u64 = 0x5234;
const LUMA_BANDS: u64 = 0x5258;

/// Matriz YCbCr del firmware stock: BT.601 full range, unidad 0x400 (== colour::BT601,
/// VERIFICADO en imaging_colour.rs:1864).
const BT601: [[i32; 3]; 3] = [[306, 601, 117], [-173, -339, 512], [512, -429, -83]];

/// Exposición relativa del modelo de sensor X-T5 (1.0 = referencia).
const EV: f64 = 1.0;
/// Ancho máximo de salida (la foto se reescala para no generar PNG enormes).
const MAX_WIDTH: usize = 1024;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = arg_value(&args, "--input").map(PathBuf::from).unwrap_or_else(default_scene);
    let out_dir = out_dir();
    std::fs::create_dir_all(&out_dir).expect("crear out/");

    // 1) Cargar la foto de escena -------------------------------------------
    let (mut img, mut iw, mut ih) = match load_png_rgb(&input) {
        Ok(v) => v,
        Err(e) => {
            eprintln!(
                "ERROR cargando la foto de escena '{}': {e}\n\
                 El harness decodifica PNG (RGB/RGBA/gris, 8-bit). Para JPG,\n\
                 conviértelo a PNG primero, o pasa --input <foto.png>.",
                input.display()
            );
            std::process::exit(2);
        }
    };
    // Reescala a <= MAX_WIDTH y recorta ambas dimensiones a múltiplo de 6 (tile X-Trans).
    (img, iw, ih) = fit_and_align(&img, iw, ih, MAX_WIDTH);
    let (width, lines) = (iw, ih);
    println!(
        "Escena: {} ({}x{} usados tras reescalar/recortar a múltiplo de 6)",
        input.display(),
        width,
        lines
    );

    // 2) "Tomar la foto": re-mosaico X-Trans con la función del emulador -----
    let response = xtrans::Response::xt5(EV);
    let raw_bytes = take_photo(&img, width, lines, &response);
    let pitch = 2 * width;
    let raw = xtrans::Raw::new(&raw_bytes, pitch, width, lines, (0, 0), xtrans::Cfa::XTrans)
        .expect("el RAW X-Trans re-mosaicado debe ser desarrollable");
    // Tabla de niveles lineales 14-bit por muestra, con el MISMO Response (develop puro).
    let levels = colour::linear_levels(&response);

    // 3) ColourPath BASE (plantilla PROVIA) ---------------------------------
    let base_words = provia_template_words();
    let base = ColourPath::from_words(words_fn(&base_words));

    // 4a/b) NUESTRA sim por registros: +saturación (croma) + contraste (curva)
    let sat_curve_words = custom_sat_curve_words();
    let custom_sat_curve = ColourPath::from_words(words_fn(&sat_curve_words));

    // 4c) NUESTRA sim por LUT 3D teal-orange sobre la BASE -------------------
    let lut_bytes = teal_orange_lut_bytes();
    let to_rgb = [[1024, 0, 1436], [1024, -352, -731], [1024, 1815, 0]]; // YCbCr->RGB (inv BT.601)
    let lut = FilmLut::from_table_bytes(&lut_bytes, to_rgb, BT601)
        .expect("el LUT 3D propio debe decodificar (matrices != 0, nodos != 0)");
    let custom_lut = ColourPath::from_words(words_fn(&base_words)).with_lut(Some(lut));

    // 5) Revela y escribe PNG para cada sim ---------------------------------
    for (name, path) in [
        ("foto_base", &base),
        ("foto_custom_sat_curve", &custom_sat_curve),
        ("foto_custom_lut", &custom_lut),
    ] {
        let rgb = render_rgb(&raw, path, &levels, width, lines);
        let file = out_dir.join(format!("{name}.png"));
        write_png(&file, width, lines, &rgb).expect("escribir PNG");
        println!("[{name}] stages: {}", path.describe());
        println!("           -> {}", file.display());
    }
    println!("\nOK: 3 PNG {width}x{lines} escritos en {}", out_dir.display());
}

// ---------------------------------------------------------------------------
// "Tomar la foto": re-mosaico X-Trans (vía fiel del emulador)
// ---------------------------------------------------------------------------

/// Re-mosaica la escena sRGB al patrón X-Trans con la MISMA función del
/// emulador (`xtrans::mosaic_line_cfa`): para cada línea, cada sitio conserva
/// la muestra de su color según el CFA. `response.mosaic_lut()` mapea el byte
/// sRGB del canal del sitio a la muestra de 16 bits del sensor.
fn take_photo(img: &[u8], width: usize, lines: usize, response: &xtrans::Response) -> Vec<u8> {
    let lut = response.mosaic_lut();
    let pitch = 2 * width;
    let mut bytes = vec![0u8; pitch * lines];
    for y in 0..lines {
        let rgb_line = &img[y * width * 3..(y + 1) * width * 3];
        let out_line = &mut bytes[y * pitch..y * pitch + width * 2];
        // site = (y, 0): la fase del CFA usa la línea absoluta, igual que Raw phase (0,0).
        xtrans::mosaic_line_cfa(xtrans::Cfa::XTrans, rgb_line, (y, 0), out_line, &lut);
    }
    bytes
}

// ---------------------------------------------------------------------------
// Definición de "nuestra sim" (words / structs que tocas para iterar)
// ---------------------------------------------------------------------------

fn words_fn(words: &BTreeMap<u64, u32>) -> impl Fn(u64) -> u32 + '_ {
    move |offset: u64| words.get(&offset).copied().unwrap_or(0)
}

/// Plantilla PROVIA: gains unidad + BT.601 + bandas de luma del firmware
/// (bounds 64,128,192,230; shifts 128,64,0,-64,-256; gains 208,224,256,304,476
/// — imaging_colour.rs:59-73). Sin matriz de croma ni curva => tono PROVIA base.
fn provia_template_words() -> BTreeMap<u64, u32> {
    let mut w = BTreeMap::new();
    // Colour gains unidad (0x100): word(GAINS)=R|G<<16, word(GAINS+4)=B.
    w.insert(GAINS, 0x0100 | 0x0100 << 16);
    w.insert(GAINS + 4, 0x0100);
    // Matriz YCbCr BT.601 (empaque "packed": 9 medias consecutivas).
    set_matrix(&mut w, YCBCR, BT601, true);
    // Bandas de luma PROVIA.
    set_luma_bands(
        &mut w,
        [64, 128, 192, 230],
        [128, 64, 0, -64, -256],
        [208, 224, 256, 304, 476],
    );
    w
}

/// NUESTRA sim por registros: PROVIA + (a) más saturación escalando la matriz de
/// croma 0x5234/0x5238 (1.40x) + (b) más contraste con una curva de tono en S.
///
/// >>> Para iterar la sim, toca AQUÍ: el factor `k` de croma y la `amount` de la
/// >>> curva (y, si quieres color-shift por canal, usa curvas distintas por CURVES[]).
fn custom_sat_curve_words() -> BTreeMap<u64, u32> {
    let mut w = provia_template_words();

    // (a) Matriz de croma: identidad 0x400 escalada 1.40 -> diagonal ~0x59A.
    //   from_words lee  m00=low(0x5234) m01=high(0x5234) ; m11=high(0x5238) m10=low(0x5238)
    // 0x5234: m00 bits12..0, m01 bits28..16 ; 0x5238: m11 bits12..0, m10 bits28..16.
    // Para saturación pura (diagonal): m00=m11=k, m01=m10=0.
    let k: u32 = 1434; // 0x400 * 1.40
    w.insert(YC_SWITCHES, w.get(&YC_SWITCHES).copied().unwrap_or(0) | 1 << 4);
    w.insert(CHROMA, k & 0x1fff); // m00=k (low), m01=0 (high)
    w.insert(CHROMA + 4, k & 0x1fff); // m11=k (low), m10=0 (high)

    // (b) Curva de tono en S (más contraste), igual en R,G,B. STEPS=0 => nudos uniformes.
    w.insert(SWITCHES, w.get(&SWITCHES).copied().unwrap_or(0) | 1 << 16);
    w.insert(STEPS, 0);
    w.insert(STEPS + 4, 0);
    let s = contrast_s_curve(0.6);
    for at in CURVES {
        set_curve(&mut w, at, &s);
    }
    w
}

/// 31 puntos 14-bit de una curva en S: mezcla identidad con smoothstep.
/// `amount` 0.0 = recta, 1.0 = smoothstep puro (más contraste).
fn contrast_s_curve(amount: f64) -> [u16; POINTS] {
    std::array::from_fn(|i| {
        let t = i as f64 / (POINTS - 1) as f64;
        let smooth = t * t * (3.0 - 2.0 * t);
        let y = t * (1.0 - amount) + smooth * amount;
        (y.clamp(0.0, 1.0) * 16383.0).round() as u16
    })
}

// --- empaquetadores de words (mismo layout que los tests del crate) ---

fn set_matrix(w: &mut BTreeMap<u64, u32>, at: u64, m: [[i32; 3]; 3], packed: bool) {
    for (row, values) in m.iter().enumerate() {
        for (col, value) in values.iter().enumerate() {
            let index = if packed { 3 * row + col } else { 4 * row + col } as u64;
            let word = at + (index / 2) * 4;
            let shift = (index % 2) * 16;
            *w.entry(word).or_default() |= ((*value as u32) & 0x1fff) << shift;
        }
    }
}

fn set_curve(w: &mut BTreeMap<u64, u32>, at: u64, points: &[u16; POINTS]) {
    for (i, pair) in points.chunks(2).enumerate() {
        let high = pair.get(1).copied().unwrap_or(0);
        w.insert(at + 4 * i as u64, u32::from(pair[0]) | u32::from(high) << 16);
    }
}

/// Bandas de luma: 4 cotas (un byte c/u en 0x5258) y 5 pares (shift 11-bit con
/// signo en la parte baja, gain 10-bit en la alta) en 0x525c + 4*i.
fn set_luma_bands(w: &mut BTreeMap<u64, u32>, bounds: [i32; 4], shift: [i32; 5], gain: [i32; 5]) {
    let packed = bounds
        .iter()
        .enumerate()
        .fold(0u32, |acc, (i, b)| acc | ((*b as u32 & 0xff) << (8 * i)));
    w.insert(LUMA_BANDS, packed);
    for i in 0..5 {
        let word = (shift[i] as u32 & 0x7ff) | ((gain[i] as u32 & 0x3ff) << 16);
        w.insert(LUMA_BANDS + 4 + 4 * i as u64, word);
    }
}

// ---------------------------------------------------------------------------
// LUT 3D propio: teal-orange suave (17^3, layout de 8 bancos / 12-bit)
// ---------------------------------------------------------------------------

/// Look teal-orange suave sobre RGB normalizado (0..1): sombras -> teal,
/// luces -> naranja, con leve realce de saturación.
///
/// >>> Para iterar la sim por LUT, toca AQUÍ: `k` (fuerza del split) y `sat`.
fn teal_orange(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb;
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    let w = luma - 0.5; // <0 sombras, >0 luces
    let k = 0.15;
    let mut out = [r + k * w, g + 0.4 * k * w, b - k * w];
    let sat = 1.08;
    for c in 0..3 {
        out[c] = (luma + (out[c] - luma) * sat).clamp(0.0, 1.0);
    }
    out
}

/// LUT 3D en el layout de 8 bancos 17^3, 12-bit, 8 bytes/nodo:
///   bank = ((b&1)<<2)|((g&1)<<1)|(r&1); index = (b>>1)*81+(g>>1)*9+(r>>1);
///   off = (bank*729 + index)*8; w0 = out_r | (out_g<<16); w1 = out_b.
fn teal_orange_lut_bytes() -> Vec<u8> {
    let axis = 17usize;
    let mut bytes = vec![0u8; 8 * 729 * 8]; // 0xb640
    for b in 0..axis {
        for g in 0..axis {
            for r in 0..axis {
                let inp = [
                    r as f64 / (axis - 1) as f64,
                    g as f64 / (axis - 1) as f64,
                    b as f64 / (axis - 1) as f64,
                ];
                let o = teal_orange(inp);
                let node: [u32; 3] =
                    std::array::from_fn(|c| (o[c] * 4095.0).round().clamp(0.0, 4095.0) as u32);
                let bank = ((b & 1) << 2) | ((g & 1) << 1) | (r & 1);
                let index = (b >> 1) * 81 + (g >> 1) * 9 + (r >> 1);
                let off = (bank * 729 + index) * 8;
                let w0 = node[0] | node[1] << 16;
                bytes[off..off + 4].copy_from_slice(&w0.to_le_bytes());
                bytes[off + 4..off + 8].copy_from_slice(&node[2].to_le_bytes());
            }
        }
    }
    bytes
}

// ---------------------------------------------------------------------------
// Render: develop 4:2:2 -> RGB
// ---------------------------------------------------------------------------

fn render_rgb(
    raw: &xtrans::Raw<'_>,
    path: &ColourPath,
    levels: &[Vec<u16>; 3],
    width: usize,
    lines: usize,
) -> Vec<u8> {
    let mut rgb = vec![0u8; width * lines * 3];
    for y in 0..lines {
        let line = colour::develop_422_line(raw, path, levels, y, width, |x| x);
        for pair in 0..width / 2 {
            let y0 = line[4 * pair] as f64;
            let y1 = line[4 * pair + 1] as f64;
            let cb = line[4 * pair + 2] as f64 - 128.0;
            let cr = line[4 * pair + 3] as f64 - 128.0;
            for (i, yy) in [y0, y1].into_iter().enumerate() {
                let x = 2 * pair + i;
                let o = (y * width + x) * 3;
                rgb[o..o + 3].copy_from_slice(&ycbcr_to_rgb(yy, cb, cr));
            }
        }
    }
    rgb
}

/// Inverso BT.601 full range (coeficientes estándar), Cb/Cr ya centrados en 0.
fn ycbcr_to_rgb(y: f64, cb: f64, cr: f64) -> [u8; 3] {
    [
        clamp8(y + 1.402 * cr),
        clamp8(y - 0.344136 * cb - 0.714136 * cr),
        clamp8(y + 1.772 * cb),
    ]
}

fn clamp8(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

// ---------------------------------------------------------------------------
// Carga / reescalado de la foto de escena
// ---------------------------------------------------------------------------

/// Decodifica un PNG a RGB8 compactado (3 bytes/pixel). Devuelve (bytes, w, h).
fn load_png_rgb(path: &PathBuf) -> Result<(Vec<u8>, usize, usize), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "imagen demasiado grande para el buffer de salida".to_string())?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!("profundidad {:?} no soportada (usa PNG 8-bit)", info.bit_depth));
    }
    let (w, h) = (info.width as usize, info.height as usize);
    let src = &buf[..info.buffer_size()];
    let rgb = match info.color_type {
        png::ColorType::Rgb => src.to_vec(),
        png::ColorType::Rgba => src.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|&v| [v, v, v]).collect(),
        png::ColorType::GrayscaleAlpha => {
            src.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0]]).collect()
        }
        other => return Err(format!("tipo de color {other:?} no soportado")),
    };
    Ok((rgb, w, h))
}

/// Reescala la imagen (vecino más próximo) para que el ancho sea <= `max_w` y
/// recorta ancho y alto al múltiplo de 6 inferior (alineación de tile X-Trans).
fn fit_and_align(img: &[u8], w: usize, h: usize, max_w: usize) -> (Vec<u8>, usize, usize) {
    let scale = if w > max_w { max_w as f64 / w as f64 } else { 1.0 };
    let tw = (((w as f64 * scale) as usize) / 6) * 6;
    let th = (((h as f64 * scale) as usize) / 6) * 6;
    let (tw, th) = (tw.max(6), th.max(6));
    let mut out = vec![0u8; tw * th * 3];
    for y in 0..th {
        let sy = (y * h) / th;
        for x in 0..tw {
            let sx = (x * w) / tw;
            let s = (sy * w + sx) * 3;
            let d = (y * tw + x) * 3;
            out[d..d + 3].copy_from_slice(&img[s..s + 3]);
        }
    }
    (out, tw, th)
}

// ---------------------------------------------------------------------------
// Encoder PNG mínimo (sin dependencias extra): RGB8, zlib "stored" + CRC/Adler
// ---------------------------------------------------------------------------

fn write_png(path: &PathBuf, width: usize, height: usize, rgb: &[u8]) -> std::io::Result<()> {
    assert_eq!(rgb.len(), width * height * 3);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // depth 8, colortype 2 (RGB)
    write_chunk(&mut out, b"IHDR", &ihdr);

    let mut raw = Vec::with_capacity(height * (1 + width * 3));
    for y in 0..height {
        raw.push(0u8); // byte de filtro 0
        let o = y * width * 3;
        raw.extend_from_slice(&rgb[o..o + width * 3]);
    }
    write_chunk(&mut out, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out)
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.finish().to_be_bytes());
}

fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut i = 0;
    if data.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while i < data.len() {
        let n = (data.len() - i).min(0xffff);
        let last = i + n >= data.len();
        out.push(if last { 1 } else { 0 });
        out.extend_from_slice(&(n as u16).to_le_bytes());
        out.extend_from_slice(&(!(n as u16)).to_le_bytes());
        out.extend_from_slice(&data[i..i + n]);
        i += n;
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

struct Crc32 {
    table: [u32; 256],
    value: u32,
}
impl Crc32 {
    fn new() -> Self {
        let mut table = [0u32; 256];
        for (n, slot) in table.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        Self { table, value: 0xffff_ffff }
    }
    fn update(&mut self, data: &[u8]) {
        for &byte in data {
            self.value =
                self.table[((self.value ^ byte as u32) & 0xff) as usize] ^ (self.value >> 8);
        }
    }
    fn finish(self) -> u32 {
        self.value ^ 0xffff_ffff
    }
}

// ---------------------------------------------------------------------------
// Rutas y args
// ---------------------------------------------------------------------------

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

/// out/ junto a este crate (independiente del cwd).
fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out")
}

/// Foto de escena por defecto: el "default-scene" del emulador (paisaje
/// "Elogio del Horizonte, Gijón", X70). La ruta del checkout puede variar.
fn default_scene() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fuji/openfugaku-tools/apps/web/src/engine/assets/default-scene.png")
}
