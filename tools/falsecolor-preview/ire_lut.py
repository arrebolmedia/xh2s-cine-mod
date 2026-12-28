# -*- coding: utf-8 -*-
"""
ire_lut.py  --  LUT de paleta IRE para FALSE COLOR (espectro continuo luma->color)
Proyecto: X-H2S cine-mod / FRENTE 2 (diseno + preview; NO toca firmware).

Esta es la FUENTE UNICA de la paleta. El script de preview la importa; el export
JSON (ire_lut.json) se genera desde aqui con build_lut()/to_json().

------------------------------------------------------------------------------
MODELO IRE <-> LUMA
------------------------------------------------------------------------------
El overlay de monitor mapea el VALOR DE LUMA del buffer a un color. Aqui se usa
por defecto el mapeo FULL-RANGE:

    IRE = 100 * luma / (2**nbits - 1)

es decir luma 0 -> 0 IRE (negro), luma max -> 100 IRE (blanco). Para material en
rango legal de video (code value 64..940 en 10-bit, 16..235 en 8-bit) se puede
cambiar a mapeo LEGAL con legal_range=True en build_lut(): ahi 64 -> 0 IRE y
940 -> 100 IRE, y lo que caiga por debajo de 64 o por encima de 940 se clampa a
las bandas de clip (morado / rojo). Clip 100%+ se dibuja siempre en la ultima
entrada (y en superblanco legal).

------------------------------------------------------------------------------
PALETA (estilo monitor de cine, referencia ARRI Alexa false color)
------------------------------------------------------------------------------
Bandas DURAS por IRE. Cada tupla es (ire_low, ire_high, (R,G,B), etiqueta).
Los bordes son [low, high); la ultima banda incluye 100.0 y todo >100 (superblanco).

------------------------------------------------------------------------------
TUNEO (como afinar bordes y colores)
------------------------------------------------------------------------------
1) MOVER un borde: cambia el ire_high de una banda Y el ire_low de la siguiente
   al MISMO numero (deben tocarse; sin huecos ni solapes). Ej.: subir el inicio
   de piel de 52 a 53 -> en la banda de medios pon (.., 53.0, ..) y en piel
   (53.0, 56.0, ..).
2) CAMBIAR un color: edita la tupla (R,G,B) (0..255) de esa banda.
3) ANADIR/QUITAR banda: inserta/borra una fila; manten la cadena de bordes
   contigua desde 0.0 hasta 100.0.
4) Tras editar, regenera:  python3 -I falsecolor_preview.py   (y --smooth).
   El JSON y los PNG se rehacen desde esta tabla (fuente unica).
5) La banda de piel (52-56) y el marcador (70-73) son ESTRECHAS a proposito:
   son "dianas" de exposicion; ensancharlas las vuelve menos utiles.
6) Rango legal vs full: build_lut(legal_range=True) reancla 0 IRE a CV 64 y
   100 IRE a CV 940 (10-bit). La tabla de bandas NO cambia, solo el mapeo.
"""

# ---------------------------------------------------------------------------
# TABLA DE BANDAS  (single source of truth)
# ---------------------------------------------------------------------------
# Referencia de diseno:
#  - Negros aplastados (morado), sombras (azul), 18% gris ~IRE 38-42 (verde),
#    piel ~IRE 52-56 (rosa) + marcador de piel-alta ~IRE 70, medios-altos (gris),
#    altas cerca de clip ~IRE 95-99 (amarillo/naranja), clip 100%+ (rojo).
BANDS = [
    # ire_low, ire_high, (R,   G,   B),   etiqueta
    (  0.0,   2.5, ( 48,   0,  96), "clip-negro / crushed blacks"),   # morado
    (  2.5,   8.0, ( 80,   0, 168), "sombra profunda"),               # violeta
    (  8.0,  20.0, (  0,  40, 255), "sombras"),                       # azul
    ( 20.0,  38.0, (  0, 160, 190), "tonos bajos (bajo gris)"),       # cian
    ( 38.0,  42.0, (  0, 190,  55), "18% gris / gris medio"),         # verde
    ( 42.0,  52.0, (105, 105, 105), "medios neutros"),                # gris
    ( 52.0,  56.0, (255, 120, 170), "piel (1 stop sobre gris)"),      # rosa
    ( 56.0,  70.0, (150, 150, 150), "medios-altos"),                  # gris claro
    ( 70.0,  73.0, (255, 175, 205), "marcador piel-alta"),            # rosa claro
    ( 73.0,  90.0, (195, 195, 195), "altos-medios (bajo clip)"),      # gris mas claro
    ( 90.0,  95.0, (255, 225,   0), "altas (acercando clip)"),        # amarillo
    ( 95.0,  99.0, (255, 140,   0), "cerca de clip (1 stop)"),        # naranja
    ( 99.0, 100.0, (255,   0,   0), "clip blanco 100%+"),             # rojo
]

# Color de clip de blanco (>100 IRE, superblanco legal): rojo saturado.
CLIP_WHITE = (255, 0, 0)
# Color de clip de negro (<0 IRE, infranegro legal): el morado de la 1a banda.
CLIP_BLACK = BANDS[0][2]


# ---------------------------------------------------------------------------
# PALETA ARRI (estilo ALEXA / salida Rec.709): 6 DIANAS + resto en GRISES
# ---------------------------------------------------------------------------
# A diferencia de la paleta "cine" de arriba (que colorea TODO el rango), el
# false color de ARRI deja la imagen en ESCALA DE GRISES y solo marca 6 dianas
# de exposicion con color. Asi se sigue viendo la foto y solo "saltan" los
# puntos clave: negro aplastado, casi-negro, 18% gris (key), piel (+1 stop),
# casi-clip y clip de blanco.
#
# AVISO DE RIGOR: estos bordes IRE son los valores de ARRI ALEXA (salida
# Rec.709) MAS DIFUNDIDOS en guias publicas; la fuente autoritativa es el white
# paper de ARRI (arri.com), que el proxy de esta sesion no alcanza, y las guias
# generales no coinciden al 100%. Pendiente: verificar contra ese white paper.
# El NUEVO false color LogC4 de ARRI (2023+) se define por zonas en stops/LogC,
# no por IRE; esto clona el esquema clasico por IRE que pidio el usuario.
ARRI_BANDS = [
    # ire_low, ire_high, (R,   G,   B),   etiqueta
    (  0.0,   2.5, (176,   0, 255), "clip negro (crushed)"),        # morado
    (  2.5,   4.0, (  0,   0, 255), "casi negro"),                  # azul
    ( 38.0,  42.0, (  0, 230,   0), "18% gris / key"),              # verde
    ( 52.0,  56.0, (255, 130, 200), "piel (+1 stop sobre gris)"),   # rosa
    ( 97.0,  99.0, (255, 255,   0), "casi clip"),                   # amarillo
    ( 99.0, 100.0, (255,   0,   0), "clip blanco 100%+"),           # rojo
]


# ---------------------------------------------------------------------------
# MAPEO LUMA <-> IRE
# ---------------------------------------------------------------------------
def _legal_edges(nbits):
    """Code values de negro (0 IRE) y blanco (100 IRE) en rango legal de video."""
    if nbits == 8:
        return 16.0, 235.0
    if nbits == 10:
        return 64.0, 940.0
    # escalado generico desde 10-bit
    scale = (2 ** nbits - 1) / 1023.0
    return 64.0 * scale, 940.0 * scale


def code_to_ire(cv, nbits, legal_range=False):
    """Convierte un code value de luma a IRE (puede salir <0 o >100 en legal)."""
    if legal_range:
        lo, hi = _legal_edges(nbits)
        return 100.0 * (cv - lo) / (hi - lo)
    return 100.0 * cv / (2 ** nbits - 1)


# ---------------------------------------------------------------------------
# CONSTRUCCION DE LA LUT
# ---------------------------------------------------------------------------
def color_for_ire_hard(ire):
    """Color de banda DURA para un IRE dado."""
    if ire < 0.0:
        return CLIP_BLACK
    if ire >= 100.0:
        return CLIP_WHITE
    for lo, hi, rgb, _ in BANDS:
        if lo <= ire < hi:
            return rgb
    # borde exacto 100.0 cae aqui
    return BANDS[-1][2]


def color_for_ire_arri(ire, gray8):
    """
    Paleta ARRI: color de diana si el IRE cae en una de las 6 bandas; si no,
    GRIS (gray8, gray8, gray8) = la luma real (passthrough de la imagen).
    """
    if ire < 0.0:
        return ARRI_BANDS[0][2]
    if ire >= 100.0:
        return ARRI_BANDS[-1][2]
    for lo, hi, rgb, _ in ARRI_BANDS:
        if lo <= ire < hi:
            return rgb
    return (gray8, gray8, gray8)


def _band_centers():
    """Lista (ire_centro, rgb) para la variante suave."""
    pts = []
    for lo, hi, rgb, _ in BANDS:
        pts.append(((lo + hi) / 2.0, rgb))
    return pts


def color_for_ire_smooth(ire):
    """
    Variante SUAVE: interpola linealmente (en RGB) entre los centros de banda.
    Fuera de los centros extremos se clampa al color de la banda de clip.
    """
    if ire <= 0.0:
        return CLIP_BLACK
    if ire >= 100.0:
        return CLIP_WHITE
    pts = _band_centers()
    if ire <= pts[0][0]:
        return pts[0][1]
    if ire >= pts[-1][0]:
        return pts[-1][1]
    for i in range(len(pts) - 1):
        c0, rgb0 = pts[i]
        c1, rgb1 = pts[i + 1]
        if c0 <= ire <= c1:
            t = (ire - c0) / (c1 - c0) if c1 > c0 else 0.0
            return tuple(int(round(a + (b - a) * t)) for a, b in zip(rgb0, rgb1))
    return pts[-1][1]


def build_lut(nbits=10, smooth=False, legal_range=False, palette="cine"):
    """
    Devuelve una lista de 2**nbits tuplas (R,G,B), indexada por el code value
    de luma. nbits=10 -> 1024 entradas; nbits=8 -> 256 entradas.

    palette="cine": paleta de espectro continuo (BANDS, colorea todo).
    palette="arri": 6 dianas (ARRI_BANDS) + resto en grises (passthrough).
    'smooth' solo aplica a la paleta "cine".
    """
    n = 2 ** nbits
    maxv = n - 1
    out = []
    if palette == "arri":
        for cv in range(n):
            ire = code_to_ire(cv, nbits, legal_range=legal_range)
            gray8 = int(round(cv / maxv * 255.0))
            out.append(tuple(color_for_ire_arri(ire, gray8)))
        return out
    picker = color_for_ire_smooth if smooth else color_for_ire_hard
    for cv in range(n):
        ire = code_to_ire(cv, nbits, legal_range=legal_range)
        out.append(tuple(picker(ire)))
    return out


def lut_to_flat_bytes(lut):
    """Aplana la LUT a bytes R,G,B,R,G,B,... (util para blit o export binario)."""
    buf = bytearray()
    for r, g, b in lut:
        buf += bytes((r, g, b))
    return bytes(buf)


def to_json(nbits=10):
    """Estructura serializable con metadatos + ambas variantes de LUT."""
    import json  # local, para no obligar la dependencia al importar
    doc = {
        "name": "xh2s-ire-false-color",
        "version": 1,
        "nbits": nbits,
        "entries": 2 ** nbits,
        "mapping": "IRE = 100 * luma / (2**nbits - 1)  (full range por defecto)",
        "clip_white_rgb": list(CLIP_WHITE),
        "clip_black_rgb": list(CLIP_BLACK),
        "bands": [
            {"ire_low": lo, "ire_high": hi, "rgb": list(rgb), "label": lbl}
            for (lo, hi, rgb, lbl) in BANDS
        ],
        "lut_hard_fullrange": [list(c) for c in build_lut(nbits, smooth=False, legal_range=False)],
        "lut_smooth_fullrange": [list(c) for c in build_lut(nbits, smooth=True, legal_range=False)],
        "arri_note": (
            "Esquema ARRI ALEXA clasico (salida Rec.709): 6 dianas + resto en "
            "grises. Bordes IRE segun guias publicas; pendiente verificar contra "
            "el white paper de ARRI (arri.com). El LogC4 false color (2023+) usa "
            "zonas en stops/LogC, no IRE."
        ),
        "bands_arri": [
            {"ire_low": lo, "ire_high": hi, "rgb": list(rgb), "label": lbl}
            for (lo, hi, rgb, lbl) in ARRI_BANDS
        ],
        "lut_arri_fullrange": [list(c) for c in build_lut(nbits, palette="arri", legal_range=False)],
    }
    return json.dumps(doc, indent=1)


if __name__ == "__main__":
    import os
    here = os.path.dirname(os.path.abspath(__file__))
    out_path = os.path.join(here, "ire_lut.json")
    with open(out_path, "w") as f:
        f.write(to_json(10))
    print("LUT JSON escrito en:", out_path)
    print("bandas:", len(BANDS), "| entradas 10-bit:", 2 ** 10)
