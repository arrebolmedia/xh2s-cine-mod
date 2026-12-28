#!/usr/bin/env python3
"""Modelo y simulación del perfil de velocidad de un *focus pull* cinematográfico (S-curve).

NO toca firmware. Es puro diseño de control: define la forma de la curva de velocidad del
enfoque y la simula por ticks de AF, para afinar la sensación ANTES de que nadie la implemente
en el binario. La implementación en firmware (localizar el drive de foco e inyectar el perfil)
es un paso aparte que requiere RE/desensamblado — fuera de este script.

Idea (como lo describe el video de edvardrants, tomado como referencia de comportamiento, no de
código): el lente arranca rápido de un sujeto a otro y DESACELERA suave al llegar (estilo Sony),
en vez del "slew a tope + parón" stock que produce overshoot y jitter.

Modelo
------
Pull normalizado de x=0 a X=1 (distancia de foco en unidades arbitrarias de la rampa).
En cada tick (dt = 1/fps) el controlador ordena una velocidad en función de la distancia restante
r = X - x:

    v_cmd = v_max * shape(r / d_brake)        con shape(u) = min(u, 1)**p

  - v_max   : velocidad máxima de slew (unid/seg). ~ "tracking speed" del menú.
  - d_brake : distancia restante a la que EMPIEZA a frenar (unid). Más grande = frena antes/ más suave.
  - p       : dureza de la desaceleración. p<1 = suelta gas antes, llegada muy suave;
              p=1 = lineal; p>1 = mantiene velocidad y frena tarde (más brusco).

Ease-in (la otra mitad de la "S"): límite de aceleración a_max por el que la velocidad no puede
saltar a v_max de golpe, así el arranque también es una rampa y no un escalón.

STOCK (comparación): slew constante v_max hasta alcanzar/pasarse, luego parón duro -> en tiempo
discreto se pasa hasta v_max*dt y corrige hacia atrás = el "steppy/jittery" que se ve.
"""
import argparse
import numpy as np


def sim_scurve(X=1.0, v_max=4.0, d_brake=0.45, p=0.7, a_max=40.0, fps=24.0, t_max=1.5):
    """Devuelve (t, x, v) del perfil S-curve."""
    dt = 1.0 / fps
    n = int(t_max / dt) + 1
    t = np.arange(n) * dt
    x = np.zeros(n)
    v = np.zeros(n)
    for k in range(1, n):
        r = X - x[k - 1]
        if r <= 0:
            x[k] = X
            v[k] = 0.0
            continue
        v_target = v_max * min(r / d_brake, 1.0) ** p
        # ease-in: limitar cambio de velocidad por tick
        dv = np.clip(v_target - v[k - 1], -a_max * dt, a_max * dt)
        v[k] = max(0.0, v[k - 1] + dv)
        step = v[k] * dt
        if step >= r:          # no pasarse del objetivo
            step = r
            v[k] = r / dt
        x[k] = x[k - 1] + step
    return t, x, v


def sim_stock(X=1.0, v_max=4.0, fps=24.0, t_max=1.5):
    """Slew constante + parón duro: overshoot/corrección en tiempo discreto."""
    dt = 1.0 / fps
    n = int(t_max / dt) + 1
    t = np.arange(n) * dt
    x = np.zeros(n)
    v = np.zeros(n)
    for k in range(1, n):
        r = X - x[k - 1]
        if abs(r) < 1e-4:
            x[k] = X
            v[k] = 0.0
            continue
        v[k] = np.sign(r) * v_max           # siempre a tope hacia el objetivo
        x[k] = x[k - 1] + v[k] * dt          # puede pasarse -> siguiente tick corrige (jitter)
    return t, x, v


def main():
    ap = argparse.ArgumentParser(description="Modelo/sim del perfil S-curve de focus pull.")
    ap.add_argument("--vmax", type=float, default=4.0)
    ap.add_argument("--dbrake", type=float, default=0.45)
    ap.add_argument("--p", type=float, default=0.7)
    ap.add_argument("--amax", type=float, default=40.0)
    ap.add_argument("--fps", type=float, default=24.0)
    ap.add_argument("--out", default="/tmp/scurve.png")
    ap.add_argument("--sweep", action="store_true", help="varias durezas p en un gráfico")
    ap.add_argument("--export", metavar="JSON", help="vuelca el perfil por defecto (tabla v vs r) a JSON y sale")
    ap.add_argument("--npts", type=int, default=65, help="puntos de la tabla exportada")
    args = ap.parse_args()

    if args.export:
        import json
        r = [i / (args.npts - 1) for i in range(args.npts)]        # distancia restante normalizada 0..1
        v = [args.vmax * min(x / args.dbrake, 1.0) ** args.p for x in r]
        vn = [x / args.vmax for x in v]                             # velocidad normalizada 0..1
        doc = {
            "_comment": "Perfil S-curve de focus pull (DISEÑO, no firmware). Curva normalizada "
                        "velocidad-vs-distancia-restante; escalar a las unidades del drive de foco "
                        "al implementar el parche. v_cmd = v_max * min(r/d_brake,1)^p.",
            "params": {"v_max": args.vmax, "d_brake": args.dbrake, "p": args.p, "a_max": args.amax},
            "table_r_vnorm": [[round(a, 5), round(b, 5)] for a, b in zip(r, vn)],
        }
        with open(args.export, "w") as f:
            json.dump(doc, f, indent=2, ensure_ascii=False)
        print("exportado:", args.export, f"({args.npts} puntos)")
        return

    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    fig, axes = plt.subplots(1, 3, figsize=(15, 4.2))
    ax_pos, ax_vel, ax_prof = axes

    # STOCK de referencia
    ts, xs, vs = sim_stock(v_max=args.vmax, fps=args.fps)
    ax_pos.plot(ts, xs, color="#b04040", lw=2, label="stock (slew+parón)")
    ax_vel.plot(ts, np.abs(vs), color="#b04040", lw=2, label="stock")

    ps = [0.4, 0.7, 1.0, 1.6] if args.sweep else [args.p]
    cmap = ["#1f77b4", "#2ca02c", "#9467bd", "#ff7f0e"]
    for i, p in enumerate(ps):
        t, x, v = sim_scurve(v_max=args.vmax, d_brake=args.dbrake, p=p, a_max=args.amax, fps=args.fps)
        lbl = f"S-curve p={p}"
        ax_pos.plot(t, x, color=cmap[i % 4], lw=2, label=lbl)
        ax_vel.plot(t, v, color=cmap[i % 4], lw=2, label=lbl)
        # perfil v vs distancia restante (la "forma" de la curva)
        r = np.linspace(0, 1, 200)
        prof = args.vmax * np.minimum(r / args.dbrake, 1.0) ** p
        ax_prof.plot(r, prof, color=cmap[i % 4], lw=2, label=lbl)

    ax_pos.axhline(1.0, color="gray", ls="--", lw=1)
    ax_pos.set_title(f"Posición de foco vs tiempo ({args.fps:.0f} fps)")
    ax_pos.set_xlabel("s"); ax_pos.set_ylabel("posición (0→1)"); ax_pos.legend(fontsize=8)
    ax_vel.set_title("Velocidad vs tiempo")
    ax_vel.set_xlabel("s"); ax_vel.set_ylabel("|v| (unid/s)"); ax_vel.legend(fontsize=8)
    ax_prof.axvline(args.dbrake, color="gray", ls=":", lw=1, label=f"d_brake={args.dbrake}")
    ax_prof.set_title("Perfil: velocidad vs distancia restante")
    ax_prof.set_xlabel("distancia restante r"); ax_prof.set_ylabel("v_cmd"); ax_prof.legend(fontsize=8)

    fig.tight_layout()
    fig.savefig(args.out, dpi=110)
    print("escrito:", args.out)


if __name__ == "__main__":
    main()
