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
const MATRIX: u64 = 0x4204; // matriz de color RGB (9 coef 13-bit, layout "no packed")
const STEPS: u64 = 0x421c;
const CURVES: [u64; 3] = [0x4224, 0x4264, 0x42a4];
const YCBCR: u64 = 0x5200;
const YC_SWITCHES: u64 = 0x5100; // bit4 matriz de croma
const CHROMA: u64 = 0x5234;
const LUMA_BANDS: u64 = 0x5258;

/// Matriz YCbCr del firmware stock: BT.601 full range, unidad 0x400 (== colour::BT601,
/// VERIFICADO en imaging_colour.rs:1864).
const BT601: [[i32; 3]; 3] = [[306, 601, 117], [-173, -339, 512], [512, -429, -83]];

/// YCbCr->RGB (inverso BT.601 full range), unidad 0x400. Para decodificar el LUT 3D.
const TO_RGB: [[i32; 3]; 3] = [[1024, 0, 1436], [1024, -352, -731], [1024, 1815, 0]];

/// Exposición relativa del modelo de sensor X-T5 (1.0 = referencia).
const EV: f64 = 1.0;
/// Ancho máximo de salida (la foto se reescala para no generar PNG enormes).
const MAX_WIDTH: usize = 1024;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Modo FIDELIDAD: revela un RAF real de Fujifilm X-Trans. `--raf <x.raf>`
    // decodifica con decode_raf.py (libraw/rawpy) y lee el mosaico CRUDO;
    // `--raf-buffer <x.rafmosaic>` lee un buffer ya decodificado (ver formato
    // en decode_raf.py). Es un modo aparte del re-mosaico de una escena sRGB.
    if let Some(raf) = arg_value(&args, "--raf") {
        run_fidelity_from_raf(&PathBuf::from(raf), &args);
        return;
    }
    if let Some(buf) = arg_value(&args, "--raf-buffer") {
        let buf = PathBuf::from(buf);
        let prefix = arg_value(&args, "--name").unwrap_or_else(|| file_stem_prefix(&buf));
        run_fidelity(&buf, &prefix, &args);
        return;
    }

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
    let lut = FilmLut::from_table_bytes(&lut_bytes, TO_RGB, BT601)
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
// Modo FIDELIDAD: revela un RAF real (mosaico X-Trans 14-bit directo)
// ---------------------------------------------------------------------------
//
// CAMINO 1 (el que usa este modo): se construye `xtrans::Raw` DIRECTAMENTE desde
// el mosaico crudo del RAF (`raw.raw_image_visible`), sin re-mosaicar ningún RGB
// cocido. El demosaico (nearest X-Trans) y el revelado los hace el emulador con
// `develop_422_line` + `ColourPath`, igual que el modo de escena. Lo ÚNICO que
// cambia es la tabla de niveles lineales: en vez de invertir una `Response`
// sintética (`colour::linear_levels`), se construye desde el black/white/WB
// REALES del RAF (ver `raf_levels`). Es necesario y fiel: las muestras del RAF
// son datos reales del sensor con su propio negro, saturación y balance.

/// Cabecera del buffer .rafmosaic (ver decode_raf.py). Todo little-endian.
struct RafMosaic {
    width: usize,
    height: usize,
    phase: (usize, usize),
    black: u32,
    white: u32,
    wb: [f64; 3],
    suggested_ev: f64,
    /// Orientación dcraw/libraw (0,3,5,6). Se aplica al RGB revelado.
    flip: u32,
    /// width*height muestras del mosaico, 16-bit LE (fila por fila).
    samples: Vec<u8>,
}

/// Decodifica el RAF invocando decode_raf.py (python3 -I) a un buffer temporal
/// y luego revela ese buffer. El RAF es un dato NO confiable: se pasa como
/// argumento, nunca se ejecuta un intérprete desde su directorio.
fn run_fidelity_from_raf(raf: &PathBuf, args: &[String]) {
    let out_dir = out_dir();
    std::fs::create_dir_all(&out_dir).expect("crear out/");
    // Prefijo de salida: --name, o el nombre base del RAF saneado.
    let prefix = arg_value(args, "--name").unwrap_or_else(|| file_stem_prefix(raf));
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("decode_raf.py");
    let buffer = out_dir.join(format!(".{prefix}_mosaic.bin"));
    let python = std::env::var("PYTHON").unwrap_or_else(|_| "python3".to_string());
    println!("Decodificando RAF con {}: {}", script.display(), raf.display());
    let status = std::process::Command::new(&python)
        .arg("-I")
        .arg(&script)
        .arg(raf)
        .arg(&buffer)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            eprintln!("ERROR: decode_raf.py salió con {s}. ¿rawpy instalado? \
                       (pip install rawpy numpy)");
            std::process::exit(3);
        }
        Err(e) => {
            eprintln!("ERROR invocando '{python}' decode_raf.py: {e}\n\
                       Instala rawpy/numpy o decodifica a mano y usa --raf-buffer.");
            std::process::exit(3);
        }
    }
    run_fidelity(&buffer, &prefix, args);
}

/// Revela un buffer .rafmosaic ya decodificado por los 3 sims (base/custom).
/// `prefix` es el nombre de los PNG: `<prefix>_base.png`, etc.
fn run_fidelity(buffer: &PathBuf, prefix: &str, args: &[String]) {
    let out_dir = out_dir();
    std::fs::create_dir_all(&out_dir).expect("crear out/");
    let m = read_raf_mosaic(buffer).unwrap_or_else(|e| {
        eprintln!("ERROR leyendo el buffer .rafmosaic '{}': {e}", buffer.display());
        std::process::exit(3);
    });
    let (width, lines) = (m.width, m.height);
    let ev = arg_value(args, "--ev").and_then(|s| s.parse::<f64>().ok()).unwrap_or(m.suggested_ev);
    println!(
        "RAF mosaico: {width}x{lines} fase=({},{}) black={} white={} wb=({:.4},{:.4},{:.4}) ev={ev:.3} flip={}",
        m.phase.0, m.phase.1, m.black, m.white, m.wb[0], m.wb[1], m.wb[2], m.flip
    );

    // RAW X-Trans directo del mosaico del RAF (sin re-mosaico).
    let pitch = 2 * width;
    let raw = xtrans::Raw::new(&m.samples, pitch, width, lines, m.phase, xtrans::Cfa::XTrans)
        .expect("el RAW X-Trans del RAF debe ser desarrollable");
    // Tabla de niveles lineales 14-bit construida desde black/white/WB del RAF.
    let levels = raf_levels(m.black, m.white, m.wb, ev);

    // Modo estudio Classic Chrome (`--cc`): base CC + escalera de saturación +
    // tweak de piel. Si no, los 3 sims habituales (base PROVIA + 2 custom).
    let cc = args.iter().any(|a| a == "--cc");
    let ourcube = args.iter().any(|a| a == "--ourcube");
    let jobs: Vec<(String, ColourPath)> = if ourcube {
        // Cubo propio: base PROVIA + 5 variantes (piel naranja + split-tone),
        // más CC-por-registros como referencia. Cada variante vuelca su .bin.
        // v2 y v3 elegidas; cada una con Color de Fuji +2 y +4 (multiplicador de
        // croma sobre CC_BASE_CHROMA: +2->1.24, +4->1.48; antes 1.0 = 0.82, apagado).
        // Barrido SOLO de la fuerza de piel (de-rosa -> naranja, selectivo a piel).
        // mid_orange fijo (medias ya aprobadas), negros limpios, Color +4 de referencia.
        let base_mid = 0.045f64;
        let skin3 = 0.3f64; // piel fijada: pull .3 (ganador)
        let sat = 1.24f64; // Color +2 base (placeholder; sat fiel = registro nativo, pendiente RE)
        // --- ENTREGABLE: base Classic-Chrome-ish (curva CC + croma) + COLOR CHROME effect (strong)
        //     = cast de gradiente completo (curva continua medida de 2 frames Fury Road) + teal
        //     selectivo en frio. Variantes con la SATURACION Fuji (Color) en +2 y +4 como
        //     referencia de visualizacion (no se hornea; es el menu Color). color_chrome=1.0 strong.
        //     Las zonas quedan en NEUTRAL: el color lo da la curva de cast, no 6 bandas.
        let cfgs = [
            ("neutra", LookCfg { skin_orange: skin3, mid_orange: base_mid, color_sat: sat, color_chrome: 0.0, cool_teal: 0.0, zones: [NEUTRAL; 6] }),
            ("cc_sat2_cchrome", LookCfg { skin_orange: 0.35, mid_orange: 0.0, color_sat: 1.24, color_chrome: 1.0, cool_teal: 0.10, zones: [NEUTRAL; 6] }),
            ("cc_sat4_cchrome", LookCfg { skin_orange: 0.45, mid_orange: 0.0, color_sat: 1.48, color_chrome: 1.0, cool_teal: 0.14, zones: [NEUTRAL; 6] }),
        ];
        let mut jobs = vec![
            // Conversion NEUTRA: solo gains unidad + YCbCr BT.601; sin luma-bands, croma ni curva.
            (format!("{prefix}_plain"), ColourPath::from_words(words_fn(&plain_words()))),
            (format!("{prefix}_base"), ColourPath::from_words(words_fn(&provia_template_words()))),
            // PROVIA real + Color Chrome effect REAL de Fujifilm (selective_colour film-1).
            {
                let cc = color_chrome_words();
                (
                    format!("{prefix}_provia_cchrome"),
                    ColourPath::from_words(words_fn(&provia_template_words()))
                        .with_selective_colour(move |o| cc.get(&o).copied().unwrap_or(0)),
                )
            },
            // PROVIA real + Color Chrome STRONG aislado (sin sat ni push) para comparar limpio.
            {
                let cc = color_chrome_words_strong();
                (
                    format!("{prefix}_provia_cchrome_strong"),
                    ColourPath::from_words(words_fn(&provia_template_words()))
                        .with_selective_colour(move |o| cc.get(&o).copied().unwrap_or(0)),
                )
            },
            // PROVIA + Color Chrome real + empuje SUTIL por tono: azul->teal, piel->naranja.
            {
                let cc = color_chrome_words();
                let push_bytes = push_cube_lut_bytes(0.15, 0.20, 0.0, 0.0, 0.0, 1.0);
                std::fs::write(out_dir.join("push_cube.bin"), &push_bytes).expect("volcar push");
                let push = FilmLut::from_table_bytes(&push_bytes, TO_RGB, BT601)
                    .expect("el push cube debe decodificar");
                (
                    format!("{prefix}_provia_cc_push"),
                    ColourPath::from_words(words_fn(&provia_template_words()))
                        .with_selective_colour(move |o| cc.get(&o).copied().unwrap_or(0))
                        .with_lut(Some(push)),
                )
            },
            // Igual + saturacion Color +4 (ESTIMADA ~1.48x croma; menu Color real no aislado).
            {
                let cc = color_chrome_words();
                let push_bytes = push_cube_lut_bytes(0.15, 0.20, 0.0, 0.0, 0.0, 1.0);
                let push = FilmLut::from_table_bytes(&push_bytes, TO_RGB, BT601)
                    .expect("el push cube debe decodificar");
                (
                    format!("{prefix}_provia_cc_push_sat4est"),
                    ColourPath::from_words(words_fn(&provia_sat_words(1.48)))
                        .with_selective_colour(move |o| cc.get(&o).copied().unwrap_or(0))
                        .with_lut(Some(push)),
                )
            },
            // Color Chrome STRONG (real, luma-only) + sat mas fuerte (1.70 est) + push.
            {
                let cc = color_chrome_words_strong();
                let push_bytes = push_cube_lut_bytes(0.15, 0.20, 0.10, 0.18, 0.3, 1.0);
                let push = FilmLut::from_table_bytes(&push_bytes, TO_RGB, BT601)
                    .expect("el push cube debe decodificar");
                (
                    format!("{prefix}_provia_ccstrong_push_sat"),
                    ColourPath::from_words(words_fn(&provia_sat_words(2.0)))
                        .with_selective_colour(move |o| cc.get(&o).copied().unwrap_or(0))
                        .with_lut(Some(push)),
                )
            },
            // NUESTRO LOOK PURO/AUTONOMO: PROVIA + nuestro cubo (push) con saturacion 1.55
            // dentro del cubo; SIN Color Chrome ni sat de camara. Es el LUT autonomo final.
            {
                let push_bytes = push_cube_lut_bytes(0.15, 0.20, 0.10, 0.18, 0.3, 1.55);
                let push = FilmLut::from_table_bytes(&push_bytes, TO_RGB, BT601)
                    .expect("el push cube debe decodificar");
                (
                    format!("{prefix}_provia_push_puro"),
                    ColourPath::from_words(words_fn(&provia_template_words())).with_lut(Some(push)),
                )
            },
            (
                format!("{prefix}_cc_skinwarm"),
                ColourPath::from_words(words_fn(&cc_words(1.05, true))),
            ),
        ];
        for (tag, cfg) in cfgs {
            let lut_bytes = our_cube_lut_bytes(&cfg);
            let cube_file = out_dir.join(format!("our_cube_{tag}.bin"));
            std::fs::write(&cube_file, &lut_bytes).expect("volcar cubo");
            let lut = FilmLut::from_table_bytes(&lut_bytes, TO_RGB, BT601)
                .expect("nuestro cubo debe decodificar (matrices != 0, nodos != 0)");
            jobs.push((
                format!("{prefix}_ourcube_{tag}"),
                ColourPath::from_words(words_fn(&provia_template_words())).with_lut(Some(lut)),
            ));
        }
        println!("[cubo] 5 variantes autoreadas en {}", out_dir.display());
        jobs
    } else if cc {
        cc_variants()
            .into_iter()
            .map(|(suffix, words)| (suffix.to_string(), ColourPath::from_words(words_fn(&words))))
            .collect()
    } else {
        let lut_bytes = teal_orange_lut_bytes();
        let lut = FilmLut::from_table_bytes(&lut_bytes, TO_RGB, BT601)
            .expect("el LUT 3D propio debe decodificar");
        vec![
            (format!("{prefix}_base"), ColourPath::from_words(words_fn(&provia_template_words()))),
            (
                format!("{prefix}_custom_sat_curve"),
                ColourPath::from_words(words_fn(&custom_sat_curve_words())),
            ),
            (
                format!("{prefix}_custom_lut"),
                ColourPath::from_words(words_fn(&provia_template_words())).with_lut(Some(lut)),
            ),
        ]
    };

    for (name, path) in &jobs {
        let full = render_rgb(&raw, path, &levels, width, lines);
        // Orientación (flip de la cámara) sobre el RGB revelado, luego preview.
        let (oriented, ow0, oh0) = apply_flip(&full, width, lines, m.flip);
        let (small, ow, oh) = downscale_rgb(&oriented, ow0, oh0, MAX_WIDTH);
        let file = out_dir.join(format!("{name}.png"));
        write_png(&file, ow, oh, &small).expect("escribir PNG");
        println!("[{name}] stages: {}", path.describe());
        println!("           -> {} ({ow}x{oh})", file.display());
    }
    let n = jobs.len();
    println!("\nOK (FIDELIDAD{}): {n} PNG escritos en {}", if cc { ", Classic Chrome" } else { "" }, out_dir.display());
}

/// Nombre base del RAF saneado a `[a-z0-9_]` para usarlo como prefijo de salida.
fn file_stem_prefix(path: &PathBuf) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("raf");
    let s: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    if s.is_empty() { "raf".to_string() } else { s }
}

/// Aplica la orientación dcraw/libraw `flip` al RGB8 revelado (en orientación de
/// sensor, w x h). Devuelve (bytes, w', h'). Valores de cámara: 0 (nada), 3
/// (180°), 5 y 6 (los dos retratos 90°). El mapeo de `flip=5` se VERIFICÓ
/// visualmente contra el retrato (sale vertical y DERECHO); `flip=6` es su
/// complementario y `flip=3` el giro de 180° (INFERIDO de la simetría dcraw).
/// Un valor desconocido se deja sin tocar.
fn apply_flip(rgb: &[u8], w: usize, h: usize, flip: u32) -> (Vec<u8>, usize, usize) {
    // Mapeo destino(dx,dy) <- fuente(sx,sy). Para los giros 90° las dims se
    // transponen: ow=h, oh=w.
    let (ow, oh): (usize, usize) = match flip {
        5 | 6 => (h, w),
        _ => (w, h),
    };
    let dest = |sx: usize, sy: usize| -> (usize, usize) {
        match flip {
            3 => (w - 1 - sx, h - 1 - sy),      // 180°
            5 => (sy, w - 1 - sx),              // transpone + voltea vertical (VERIFICADO)
            6 => (h - 1 - sy, sx),              // complementario de 5
            _ => (sx, sy),                      // 0 u otro: identidad
        }
    };
    if flip != 3 && flip != 5 && flip != 6 {
        return (rgb.to_vec(), w, h);
    }
    let mut out = vec![0u8; ow * oh * 3];
    for sy in 0..h {
        for sx in 0..w {
            let (dx, dy) = dest(sx, sy);
            let s = (sy * w + sx) * 3;
            let d = (dy * ow + dx) * 3;
            out[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
        }
    }
    (out, ow, oh)
}

/// Parsea la cabecera + muestras del buffer .rafmosaic.
fn read_raf_mosaic(path: &PathBuf) -> Result<RafMosaic, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() < 52 || &bytes[0..4] != b"RAFM" {
        return Err("magic 'RAFM' ausente o buffer demasiado corto".into());
    }
    let u32_at = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let f32_at = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let version = u32_at(4);
    if version != 2 {
        return Err(format!("versión {version} de .rafmosaic no soportada (espero 2)"));
    }
    let width = u32_at(8) as usize;
    let height = u32_at(12) as usize;
    let phase = (u32_at(16) as usize, u32_at(20) as usize);
    let black = u32_at(24);
    let white = u32_at(28);
    let wb = [f32_at(32) as f64, f32_at(36) as f64, f32_at(40) as f64];
    let suggested_ev = f32_at(44) as f64;
    let flip = u32_at(48);
    const HDR: usize = 52;
    let need = width.checked_mul(height).and_then(|p| p.checked_mul(2)).ok_or("tamaño inválido")?;
    let samples = bytes.get(HDR..HDR + need).ok_or("payload de muestras incompleto")?.to_vec();
    if white <= black {
        return Err(format!("white({white}) <= black({black})"));
    }
    Ok(RafMosaic { width, height, phase, black, white, wb, suggested_ev, flip, samples })
}

/// Tabla de niveles lineales 14-bit por muestra y canal, construida desde los
/// datos REALES del RAF: resta el negro, escala a [0,1] por el rango
/// black..white, aplica el balance de blancos (verde=referencia) y la
/// exposición `ev`, y clampa a [0,FULL]. La salida es LINEAL: el `ColourPath`
/// aplica después la curva sRGB y la matriz YCbCr (ver imaging_colour.rs:2081).
fn raf_levels(black: u32, white: u32, wb: [f64; 3], ev: f64) -> [Vec<u16>; 3] {
    const FULL: f64 = 16383.0; // 0x3fff, == imaging_colour::FULL (VERIFICADO)
    let denom = (white - black) as f64;
    std::array::from_fn(|c| {
        (0..=u16::MAX)
            .map(|s| {
                let n = ((f64::from(s) - f64::from(black)) / denom).max(0.0);
                let lin = (ev * wb[c] * n).clamp(0.0, 1.0);
                (lin * FULL).round() as u16
            })
            .collect()
    })
}

/// Reescala RGB8 (nearest) para que el ancho sea <= `max_w`. Devuelve (bytes, w, h).
fn downscale_rgb(rgb: &[u8], w: usize, h: usize, max_w: usize) -> (Vec<u8>, usize, usize) {
    if w <= max_w {
        return (rgb.to_vec(), w, h);
    }
    let scale = max_w as f64 / w as f64;
    let (tw, th) = (max_w, ((h as f64 * scale) as usize).max(1));
    let mut out = vec![0u8; tw * th * 3];
    for y in 0..th {
        let sy = (y * h) / th;
        for x in 0..tw {
            let sx = (x * w) / tw;
            let s = (sy * w + sx) * 3;
            let d = (y * tw + x) * 3;
            out[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
        }
    }
    (out, tw, th)
}

// ---------------------------------------------------------------------------
// Estudio "Classic Chrome": base CC + escalera de saturación + tweak de piel
// ---------------------------------------------------------------------------
//
// IMPORTANTE (rigor): los parámetros EXACTOS de Classic Chrome del firmware
// (matriz/croma/curvas/bandas de luma y su LUT 3D del banco @0x1d1dd88) **no**
// están en este entorno: el emulador NO los trae como datos estáticos (solo
// modela la ruta de color genérica y valida CC leyendo los registros que
// programa un run con firmware real), no hay fixtures capturados (rifp-*.json)
// en el repo, y no hay imagen de firmware para bootear y capturar
// (XT5_RIFP_CAPTURE). Por eso `cc_words` es una **APROXIMACIÓN por registros
// (INFERIDA)** del *look* de Classic Chrome, no sus coeficientes reales:
//   - croma (saturación) por debajo de 1.0: CC es de color apagado/mate;
//   - curva tonal con sombras más profundas y altas luces retenidas;
//   - bandas de luma de PROVIA como sustituto (las de CC se desconocen);
//   - matriz de color identidad (no invento el *hue* exacto de CC).
// Captura los rasgos VISIBLES y defendibles de CC (apagado + contraste), no su
// firma de tono/hue exacta. Documentado así en el README y el reporte.

/// Croma base (saturación) de la aproximación de Classic Chrome, en unidades
/// 0x400 (1.0). 0.82 = apagado respecto a PROVIA. INFERIDO.
const CC_BASE_CHROMA: f64 = 0.82;

/// Matriz de color "calidez de piel" (unidad 0x400). Cada fila suma 0x400, así
/// que los GRISES se preservan (sin tinte de WB); los colores cálidos (piel,
/// dominante en rojo) se saturan/calientan más que los fríos. No es selectiva
/// por tono real (el pipeline no lo permite sin el stage selective/extra
/// colour), pero dirige el efecto a la piel sin volverla naranja ni magenta.
/// INFERIDA (ajustada a ojo sobre el retrato).
const SKIN_WARM_MATRIX: [[i32; 3]; 3] = [
    [1085, -31, -30], // R: +saturación/calidez (suma 1024)
    [0, 1024, 0],     // G: sin cambio
    [-10, -20, 1054], // B: +saturación menor que R -> sesgo cálido (suma 1024)
];

/// OETF sRGB (nivel lineal 0..1 -> valor de display 0..1). Réplica de
/// `xtrans::srgb_byte` en f64. VERIFICADO contra el crate.
fn srgb_oetf(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.0031308 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// Curva tonal estilo Classic Chrome (INFERIDA). CLAVE: una curva activa
/// REEMPLAZA la codificación sRGB declarada (imaging_colour.rs:115-116), así que
/// la curva DEBE incluir el OETF sRGB y encima aplicar el *look* de CC: negros
/// ligeramente levantados (mate/"polvoriento", firma de CC), contraste suave en
/// medios y altas luces apenas retenidas. Con `lift=0, ceil=1, a=0` sería
/// idéntica a la base PROVIA. 31 puntos 14-bit.
fn classic_chrome_curve() -> [u16; POINTS] {
    std::array::from_fn(|i| {
        let t = i as f64 / (POINTS - 1) as f64; // nivel lineal de entrada
        let mut d = srgb_oetf(t); // valor de display (= codificación declarada)
        // Contraste suave en espacio de display.
        let a = 0.10;
        let s = d * d * (3.0 - 2.0 * d);
        d = d * (1.0 - a) + s * a;
        // Mate: negros a ~0.04, blancos a ~0.97 (flat, look documental de CC).
        let (lift, ceil) = (0.04, 0.97);
        d = lift + (ceil - lift) * d;
        (d.clamp(0.0, 1.0) * 16383.0).round() as u16
    })
}

/// Words de la aproximación Classic Chrome: PROVIA (gains, BT.601, bandas de
/// luma) + curva CC + croma `CC_BASE_CHROMA * chroma_scale`; con `warm`, añade
/// la matriz de color de calidez de piel. INFERIDA (ver nota arriba).
fn cc_words(chroma_scale: f64, warm: bool) -> BTreeMap<u64, u32> {
    let mut w = provia_template_words();

    // Curva tonal CC (igual en R,G,B). STEPS=0 => nudos uniformes.
    w.insert(SWITCHES, w.get(&SWITCHES).copied().unwrap_or(0) | 1 << 16);
    w.insert(STEPS, 0);
    w.insert(STEPS + 4, 0);
    let curve = classic_chrome_curve();
    for at in CURVES {
        set_curve(&mut w, at, &curve);
    }

    // Croma (saturación) apagada, escalable.
    let k = (0x400 as f64 * CC_BASE_CHROMA * chroma_scale).round().clamp(0.0, 8191.0) as u32;
    w.insert(YC_SWITCHES, w.get(&YC_SWITCHES).copied().unwrap_or(0) | 1 << 4);
    w.insert(CHROMA, k & 0x1fff);
    w.insert(CHROMA + 4, k & 0x1fff);

    // Tweak de piel: matriz de color cálida (preserva grises).
    if warm {
        w.insert(SWITCHES, w.get(&SWITCHES).copied().unwrap_or(0) | 1 << 8);
        set_matrix(&mut w, MATRIX, SKIN_WARM_MATRIX, false);
    }
    w
}

/// Las variantes del estudio Classic Chrome: (sufijo de archivo, words).
fn cc_variants() -> Vec<(&'static str, BTreeMap<u64, u32>)> {
    vec![
        ("cc_base", cc_words(1.0, false)),
        ("cc_sat090", cc_words(0.9, false)),
        ("cc_sat100", cc_words(1.0, false)),
        ("cc_sat110", cc_words(1.1, false)),
        ("cc_sat120", cc_words(1.2, false)),
        ("cc_skinwarm", cc_words(1.05, true)),
    ]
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
/// Color Chrome effect REAL de Fujifilm, bloque selective_colour TRAZADO del firmware para
/// film-1/4 (PROVIA/Classic Chrome). Decodifica a X100VI profile 12 = Color Chrome weak + FX
/// Blue strong. 42 words desde SELECTIVE_ENABLE (0xffd08100, offset 0x6100). Copiado de
/// openfugaku crates/emulator-xp5-imaging (SELECTIVE_FILM1); se aplica con with_selective_colour.
const SELECTIVE_ENABLE: u64 = 0x6100;
const COLOR_CHROME_FILM1: [u32; 42] = [
    0x0000_0001, 0x0000_0001, 0x1f50_1e91, 0x1f17_0000, 0x1da8_0258, 0x0000_0000, 0x02d0_0000,
    0x0000_1df0, 0x00fa_a011, 0x00fa_e0a0, 0x00fa_e0a0, 0x00fa_a011, 0x00fa_a011, 0x00fa_a011,
    0x071b_0000, 0x0000_0000, 0x0400_0000, 0x0000_0000, 0x0400_0000, 0x0000_0000, 0x071b_0000,
    0x0000_0000, 0x071b_0000, 0x0000_0000, 0x071b_0000, 0x0000_0000, 0x008f_0080, 0x0000_0000,
    0x0380_0100, 0x0000_0000, 0x0380_0100, 0x0000_0000, 0x008f_0080, 0x0000_0000, 0x008f_0080,
    0x0000_0000, 0x008f_0080, 0x0000_0000, 0x0053_002f, 0x00c2_009c, 0x011e_015b, 0x0200_0200,
];
fn color_chrome_words() -> BTreeMap<u64, u32> {
    COLOR_CHROME_FILM1
        .iter()
        .enumerate()
        .map(|(i, v)| (SELECTIVE_ENABLE + 4 * i as u64, *v))
        .collect()
}

/// Color Chrome STRONG: el bloque trazado es Color Chrome weak (nodos familia 0 a escala 256) +
/// FX Blue strong. Escalo los nodos Color Chrome 256->512 (la ley real weak->strong), via
/// selective_round: primary[1] -229 (0x71b) -> -458 (0x636); secondary[0,1] 128,143 -> 256,286.
/// Nodos Color Chrome = 0,3,4,5 => primary words 14,20,22,24 y secondary words 26,32,34,36.
/// Sigue siendo luma-only; solo densifica mas los saturados.
fn color_chrome_words_strong() -> BTreeMap<u64, u32> {
    let mut arr = COLOR_CHROME_FILM1;
    for &i in &[14usize, 20, 22, 24] {
        arr[i] = 0x0636_0000; // primary[1] = -458 (strong)
    }
    for &i in &[26usize, 32, 34, 36] {
        arr[i] = 0x011e_0100; // secondary[0,1] = 256, 286 (strong)
    }
    arr.iter()
        .enumerate()
        .map(|(i, v)| (SELECTIVE_ENABLE + 4 * i as u64, *v))
        .collect()
}

/// PROVIA real + saturacion global via matriz de croma 2x2 diagonal (0x5234/0x5238), unidad
/// 0x400 = 1.0. `mult` = multiplicador de croma. ESTIMACION del menu Color de Fuji (la funcion
/// real paso->ganancia del setter Color 0x373af00 no esta aislada): +4 ~= 1.48x.
fn provia_sat_words(mult: f64) -> BTreeMap<u64, u32> {
    let mut w = provia_template_words();
    let k = (0x400 as f64 * mult).round().clamp(0.0, 8191.0) as u32;
    w.insert(YC_SWITCHES, w.get(&YC_SWITCHES).copied().unwrap_or(0) | 1 << 4);
    w.insert(CHROMA, k & 0x1fff); // m00 (low)
    w.insert(CHROMA + 4, k & 0x1fff); // m11 (low)
    w
}

/// Conversion NEUTRA (RAF -> JPG, sin film sim): gains unidad + YCbCr BT.601.
/// Sin luma-bands, sin matriz de croma, sin curva de tono: lo mas crudo que revela el path.
fn plain_words() -> BTreeMap<u64, u32> {
    let mut w = BTreeMap::new();
    w.insert(GAINS, 0x0100 | 0x0100 << 16);
    w.insert(GAINS + 4, 0x0100);
    set_matrix(&mut w, YCBCR, BT601, true);
    w
}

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

/// NUESTRO look horneado como transform RGB->RGB (para el cubo), replicando las
/// ops de `cc_words` en espacio de display: matriz skin-warm + curva CC (contraste
/// suave + mate) + croma CC (desaturación hacia luma). Entrada = RGB display 0..1
/// de la base PROVIA; la base ya encode, por eso aquí NO se aplica el OETF.
/// Config del grade propio por encima de la curva CC (todo en unidades 0..1).
/// Grade de una zona tonal (banda de luma). lift mueve la luma (+ sube, - baja),
/// gain la multiplica (contraste; 1.0 = neutro), tint es un cast RGB (0 = sin color).
#[derive(Clone, Copy)]
struct Zone {
    lift: f64,
    gain: f64,
    tint: [f64; 3],
}
const NEUTRAL: Zone = Zone { lift: 0.0, gain: 1.0, tint: [0.0, 0.0, 0.0] };
/// Centros de las 6 bandas en luma (display 0..1): negro, sombras profundas, sombras,
/// luces, luces altas, especulares.
const ZONE_CENTERS: [f64; 6] = [0.0, 0.12, 0.28, 0.55, 0.80, 0.97];
/// Ancho de solape de las bandas (sigma gaussiana). Mas ancho = transiciones mas suaves.
const ZONE_SIGMA: f64 = 0.14;

#[derive(Clone, Copy)]
struct LookCfg {
    skin_orange: f64, // empuje de piel hacia naranja
    mid_orange: f64,  // sombras medias -> naranja (negros profundos limpios, sin tinte)
    color_sat: f64,   // multiplicador de croma sobre CC_BASE_CHROMA (= Color de Fuji)
    color_chrome: f64, // intensidad del cast de gradiente completo (Color Chrome effect); 0=off, 1=strong
    cool_teal: f64,   // teal SELECTIVO en pixeles frios (B>R): metal/fierros, no la sombra calida
    zones: [Zone; 6], // grade por zona (negro..especulares); [NEUTRAL;6] = sin cambio
}

/// sRGB EOTF (display -> lineal), inverso de `srgb_oetf`.
fn srgb_eotf(d: f64) -> f64 {
    let d = d.clamp(0.0, 1.0);
    if d <= 0.04045 {
        d / 12.92
    } else {
        ((d + 0.055) / 1.055).powf(2.4)
    }
}

/// RGB (0..1) -> HSV (H en grados 0..360, S 0..1, V 0..1).
fn rgb_to_hsv(c: [f64; 3]) -> (f64, f64, f64) {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if mx == 0.0 { 0.0 } else { d / mx };
    (h.rem_euclid(360.0), s, mx)
}

/// HSV -> RGB (0..1).
fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - ((hp.rem_euclid(2.0)) - 1.0).abs());
    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = v - c;
    [r1 + m, g1 + m, b1 + m]
}

// CAST de GRADIENTE COMPLETO: curva continua (33 nodos, luma 0..1) del cast de color
// (R-Y,G-Y,B-Y) MEDIDO como promedio de 2 frames Fury Road. Reemplaza la aproximacion de
// 6 bandas por una ley continua -> sin costuras, fiel al gradiente real. Nodo 0 neutralizado
// (negro real medido ~neutro). Se interpola linealmente y se escala por color_chrome.
const CAST_N: usize = 33;
const CAST_DR: [f64; CAST_N] = [0.0007, 0.0110, 0.0172, 0.0255, 0.0354, 0.0462, 0.0572, 0.0681, 0.0790, 0.0897, 0.1002, 0.1104, 0.1197, 0.1273, 0.1324, 0.1351, 0.1354, 0.1331, 0.1277, 0.1203, 0.1127, 0.1055, 0.0988, 0.0929, 0.0879, 0.0836, 0.0794, 0.0751, 0.0713, 0.0684, 0.0662, 0.0646, 0.0635];
const CAST_DG: [f64; CAST_N] = [0.0, -0.0017, -0.0036, -0.0061, -0.0091, -0.0124, -0.0158, -0.0192, -0.0225, -0.0259, -0.0293, -0.0325, -0.0356, -0.0382, -0.0400, -0.0411, -0.0416, -0.0415, -0.0408, -0.0396, -0.0383, -0.0371, -0.0358, -0.0347, -0.0337, -0.0328, -0.0317, -0.0307, -0.0297, -0.0290, -0.0285, -0.0281, -0.0279];
const CAST_DB: [f64; CAST_N] = [-0.0015, -0.0201, -0.0268, -0.0355, -0.0460, -0.0573, -0.0687, -0.0799, -0.0911, -0.1019, -0.1122, -0.1219, -0.1306, -0.1373, -0.1412, -0.1424, -0.1408, -0.1353, -0.1251, -0.1117, -0.0983, -0.0859, -0.0746, -0.0650, -0.0571, -0.0506, -0.0447, -0.0392, -0.0341, -0.0300, -0.0268, -0.0245, -0.0230];

fn cast_at(y: f64) -> [f64; 3] {
    let t = y.clamp(0.0, 1.0) * (CAST_N - 1) as f64;
    let i0 = t.floor() as usize;
    let i1 = (i0 + 1).min(CAST_N - 1);
    let f = t - i0 as f64;
    [
        CAST_DR[i0] + (CAST_DR[i1] - CAST_DR[i0]) * f,
        CAST_DG[i0] + (CAST_DG[i1] - CAST_DG[i0]) * f,
        CAST_DB[i0] + (CAST_DB[i1] - CAST_DB[i0]) * f,
    ]
}

fn our_look(rgb: [f64; 3], k: &LookCfg) -> [f64; 3] {
    // 1) matriz skin-warm (unidad 1024; filas suman 1024 => grises intactos)
    let m = SKIN_WARM_MATRIX;
    let mut c: [f64; 3] = std::array::from_fn(|i| {
        (m[i][0] as f64 * rgb[0] + m[i][1] as f64 * rgb[1] + m[i][2] as f64 * rgb[2]) / 1024.0
    });
    // 2) curva CC EN DOMINIO LINEAL (igual que los registros): linealizo la señal
    //    de display de la base ANTES de la curva (la curva ya re-aplica el OETF).
    //    Esto corrige el lavado por doble gamma y casa el contraste con CC.
    let curve = classic_chrome_curve(); // [u16; POINTS], 0..16383
    for ch in c.iter_mut() {
        let lin = srgb_eotf(*ch);
        let x = lin.clamp(0.0, 1.0) * (POINTS - 1) as f64;
        let i0 = x.floor() as usize;
        let i1 = (i0 + 1).min(POINTS - 1);
        let f = x - i0 as f64;
        let v = curve[i0] as f64 * (1.0 - f) + curve[i1] as f64 * f;
        *ch = v / 16383.0;
    }
    // 3) croma CC: desaturar hacia luma por CC_BASE_CHROMA
    let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    for ch in c.iter_mut() {
        *ch = (luma + (*ch - luma) * CC_BASE_CHROMA * k.color_sat).clamp(0.0, 1.0);
    }
    // 4) naranja en sombras medias + piel naranja; NEGROS PROFUNDOS LIMPIOS (sin tinte).
    let y = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let w_mid = (1.0 - (y - 0.30).abs() / 0.18).clamp(0.0, 1.0); // banda de sombras medias
    c[0] += k.mid_orange * w_mid; // R arriba
    c[2] -= 0.5 * k.mid_orange * w_mid; // B abajo => naranja (no rojo puro)
    // Piel SELECTIVA: R el canal dominante (incluye piel rosada, donde B puede pasar a G),
    // en TODOS los tonos (sin sesgo por luma). Giro rosa -> naranja: B abajo + G un pelin
    // arriba (no hacia el rojo). Techo de croma para no tocar rojos/labios muy saturados.
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    let chroma = mx - mn;
    let second = c[1].max(c[2]);
    let dom = ((c[0] - second) / 0.04).clamp(0.0, 1.0); // R domina, SUAVE (sin umbral duro = sin bandeo)
    let chroma_w =
        (chroma / 0.10).clamp(0.0, 1.0) * (1.0 - ((chroma - 0.40) / 0.30).clamp(0.0, 1.0));
    let skin = dom * chroma_w;
    // rosa -> naranja por ROTACION DE HUE a ~28 grados, manteniendo S y V intactos (NO sube
    // saturacion: solo cambia el tono). Mezclamos original con la version rotada por el mask.
    let amt = (k.skin_orange * skin).clamp(0.0, 1.0);
    if amt > 0.0 {
        let (h, s, v) = rgb_to_hsv(c);
        let hh = if h > 300.0 { h - 360.0 } else { h }; // envolver rosa (~350) a negativo
        let oriented = hsv_to_rgb(hh + (28.0 - hh), s, v); // destino naranja, misma S y V
        for i in 0..3 {
            c[i] = c[i] * (1.0 - amt) + oriented[i] * amt;
        }
    }
    // 5) GRADE POR ZONA: 6 bandas de luma con pesos gaussianos NORMALIZADOS (particion de
    //    unidad, C-infinito => sin costuras ni bandeo). Cada zona aporta lift (luma), gain
    //    (contraste) y tint (cast RGB), ponderados por su peso. zones = [NEUTRAL;6] => identidad.
    let yz = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let mut w = [0.0f64; 6];
    let mut wsum = 0.0;
    for i in 0..6 {
        let d = (yz - ZONE_CENTERS[i]) / ZONE_SIGMA;
        w[i] = (-0.5 * d * d).exp();
        wsum += w[i];
    }
    let (mut lift, mut gain, mut tint) = (0.0, 0.0, [0.0f64; 3]);
    for i in 0..6 {
        let wi = w[i] / wsum; // normalizado => sum(wi)=1
        lift += wi * k.zones[i].lift;
        gain += wi * k.zones[i].gain;
        for j in 0..3 {
            tint[j] += wi * k.zones[i].tint[j];
        }
    }
    let ynew = yz * gain + lift; // luma reescalada/desplazada por zona
    let dl = ynew - yz; // delta de luma: mismo a los 3 canales => conserva color
    // gate de luma: protege el NEGRO real (cast neutro, medido) de que el ambar de
    // sombras le sangre; smoothstep 0.03..0.12 => tint=0 en los pixeles mas oscuros.
    let gf = ((yz - 0.03) / 0.09).clamp(0.0, 1.0);
    let gf = gf * gf * (3.0 - 2.0 * gf);
    for j in 0..3 {
        c[j] += dl + tint[j] * gf;
    }
    // 5b) CAST DE GRADIENTE COMPLETO (Color Chrome effect): curva continua medida, con gate
    //     de luma que protege el negro real. Escala por color_chrome (1=strong).
    if k.color_chrome != 0.0 {
        let yy = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]).clamp(0.0, 1.0);
        let d = cast_at(yy);
        let g = ((yy - 0.03) / 0.09).clamp(0.0, 1.0);
        let g = g * g * (3.0 - 2.0 * g);
        for j in 0..3 {
            c[j] += k.color_chrome * d[j] * g;
        }
    }
    // 6) TEAL SELECTIVO en objetos frios (B>R): metal/fierros/tela fria -> complementario.
    //    Gate SUAVE por "cuanto B supera a R" (sin umbral => sin bandeo). NO toca lo calido
    //    (sombra/piel/roca, donde B<R => cool=0). Direccion medida: R-,G+,B+ ~(-2,+1,+1).
    let cool = ((c[2] - c[0]) / 0.07).clamp(0.0, 1.0);
    let t = k.cool_teal * cool;
    c[0] -= t * 0.10;
    c[1] += t * 0.05;
    c[2] += t * 0.04;
    for ch in c.iter_mut() {
        *ch = ch.clamp(0.0, 1.0);
    }
    c
}

/// Cubo propio (mismo layout 17^3 / 8 bancos / 12-bit que `teal_orange_lut_bytes`).
/// Empuje SUTIL de croma por tono sobre RGB ya revelado (PROVIA). Solo rota hue: piel -> naranja
/// y azul -> teal; no toca tono ni satura. `skin_orange` y `blue_teal` son intensidades 0..~0.3.
fn push_look(rgb: [f64; 3], skin_orange: f64, blue_teal: f64, dark_teal: f64, shadow_dark: f64, mid_warm_dark: f64, saturate: f64) -> [f64; 3] {
    let mut c = rgb;
    // SATURACION autonoma: sube croma alrededor del gris (luma). 1.0 = sin cambio. Para el LUT
    // autonomo (sin menu Color/Chrome en camara) ~1.55 iguala el croma de PROVIA+CC+sat.
    if saturate != 1.0 {
        let g = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for ch in c.iter_mut() {
            *ch = (g + (*ch - g) * saturate).clamp(0.0, 1.0);
        }
    }
    // OSCUROS -> teal: tint gateado a sombras (pico ~luma 0.15, cae a 0 en medios), con una
    // leve proteccion del negro absoluto para que no quede fango. teal = menos R, mas G/B.
    if dark_teal != 0.0 {
        let y = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let wlo = (1.0 - (y / 0.35).clamp(0.0, 1.0)).clamp(0.0, 1.0); // 1 en negro, 0 en y>=0.35
        let wlo = wlo * wlo * (3.0 - 2.0 * wlo); // suave
        // Negros mas oscuros LIMPIOS (neutros): teal entra en sombra levantada, no en el negro.
        let blk = ((y - 0.04) / 0.06).clamp(0.0, 1.0);
        let blk = blk * blk * (3.0 - 2.0 * blk); // 0 bajo y=0.04, 1 sobre y=0.10
        // GUARDA DE CALIDOS: el teal se salta lo calido (R domina) -> pelo/piel en sombra
        // quedan intactos; teal solo en oscuros neutros/frios (como en Fury Road).
        let warm = ((c[0] - c[1].max(c[2])) / 0.03).clamp(0.0, 1.0);
        let t = dark_teal * wlo * blk * (1.0 - warm);
        c[0] -= t * 0.6;
        c[1] += t * 0.3; // mas verde
        c[2] += t * 0.4;
    }
    // piel -> naranja (selectiva: R dominante, con techo de croma para no tocar rojos saturados)
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    let chroma = mx - mn;
    let second = c[1].max(c[2]);
    let dom = ((c[0] - second) / 0.04).clamp(0.0, 1.0);
    let chroma_w =
        (chroma / 0.10).clamp(0.0, 1.0) * (1.0 - ((chroma - 0.40) / 0.30).clamp(0.0, 1.0));
    let amt = (skin_orange * dom * chroma_w).clamp(0.0, 1.0);
    if amt > 0.0 {
        let (h, s, v) = rgb_to_hsv(c);
        let hh = if h > 300.0 { h - 360.0 } else { h };
        let oriented = hsv_to_rgb(hh + (28.0 - hh), s, v); // destino ~28 grados (naranja), misma S/V
        for i in 0..3 {
            c[i] = c[i] * (1.0 - amt) + oriented[i] * amt;
        }
    }
    // azul -> teal (selectiva: B dominante). Rota hue hacia ~190 grados (teal), misma S/V.
    let mx2 = c[0].max(c[1]).max(c[2]);
    let mn2 = c[0].min(c[1]).min(c[2]);
    let chroma2 = mx2 - mn2;
    let bdom = ((c[2] - c[0].max(c[1])) / 0.04).clamp(0.0, 1.0);
    let bamt = (blue_teal * bdom * (chroma2 / 0.08).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if bamt > 0.0 {
        let (h, s, v) = rgb_to_hsv(c);
        let oriented = hsv_to_rgb(178.0, s, v); // mas verdoso (antes 190)
        for i in 0..3 {
            c[i] = c[i] * (1.0 - bamt) + oriented[i] * bamt;
        }
    }
    // SOMBRAS MEDIAS calidas + un poco mas oscuras: banda gaussiana centrada en luma 0.33.
    // Baja G y B (calienta y densifica), deja R. Vector neto = warm[0,+.008,-.039]-dark[.047]*1.
    if mid_warm_dark != 0.0 {
        let ym = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let wm = (-((ym - 0.33).powi(2)) / (2.0 * 0.10 * 0.10)).exp();
        let k = mid_warm_dark * wm;
        c[1] -= k * 0.039;
        c[2] -= k * 0.086;
    }
    // OSCURECER SOMBRAS (suave): reduce luma en sombras (pico en negro, cae a 0 en y>=0.45),
    // preservando el tono (escala los 3 canales por igual).
    if shadow_dark != 0.0 {
        let ys = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let sw = (1.0 - (ys / 0.45).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let sw = sw * sw * (3.0 - 2.0 * sw);
        let f = 1.0 - shadow_dark * sw;
        for ch in c.iter_mut() {
            *ch *= f;
        }
    }
    // LIMPIAR negros mas oscuros: neutraliza CUALQUIER tint en el negro profundo. Gate ENSANCHADO
    // a y<0.12 (cubre ~2 nodos del cubo 17^3) para que la interpolacion no sangre teal al negro.
    let yk = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let kill = (1.0 - (yk / 0.12).clamp(0.0, 1.0)).clamp(0.0, 1.0); // 1 en negro, 0 en y>=0.12
    let kill = kill * kill * (3.0 - 2.0 * kill);
    if kill > 0.0 {
        for ch in c.iter_mut() {
            *ch = *ch * (1.0 - kill) + yk * kill;
        }
    }
    for ch in c.iter_mut() {
        *ch = ch.clamp(0.0, 1.0);
    }
    c
}

/// Cubo 17^3 del empuje sutil (mismo layout que our_cube_lut_bytes, pero con push_look).
fn push_cube_lut_bytes(skin_orange: f64, blue_teal: f64, dark_teal: f64, shadow_dark: f64, mid_warm_dark: f64, saturate: f64) -> Vec<u8> {
    let axis = 17usize;
    let mut bytes = vec![0u8; 8 * 729 * 8];
    for b in 0..axis {
        for g in 0..axis {
            for r in 0..axis {
                let inp = [
                    r as f64 / (axis - 1) as f64,
                    g as f64 / (axis - 1) as f64,
                    b as f64 / (axis - 1) as f64,
                ];
                let o = push_look(inp, skin_orange, blue_teal, dark_teal, shadow_dark, mid_warm_dark, saturate);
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

fn our_cube_lut_bytes(k: &LookCfg) -> Vec<u8> {
    let axis = 17usize;
    let mut bytes = vec![0u8; 8 * 729 * 8];
    for b in 0..axis {
        for g in 0..axis {
            for r in 0..axis {
                let inp = [
                    r as f64 / (axis - 1) as f64,
                    g as f64 / (axis - 1) as f64,
                    b as f64 / (axis - 1) as f64,
                ];
                let o = our_look(inp, k);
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
