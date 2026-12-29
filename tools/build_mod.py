#!/usr/bin/env python3
"""
build_mod.py - ensambla y VERIFICA el paquete de parches del mod (mod/patches.json)
contra los streams reales (la version la fija mod/patches.json; hoy 7.31). No reescribe
el DAT: produce los streams parcheados (para boot-validar en emulador) y un resumen.

Uso:
  python tools/build_mod.py --patches mod/patches.json --streams <dir con stream_00.bin/stream_01.bin>
  python tools/build_mod.py ... --emit-fixed <dir>   # escribe stream_XX_fixed.bin
(Windows: el script fuerza UTF-8, no necesitas -X utf8. En Linux el open() ya era UTF-8.)

Verifica cada 'word' de las features 'active': el valor 'old' debe coincidir byte-a-byte
en el stream. Si alguno no coincide, aborta sin escribir nada.
"""
import argparse, json, struct, hashlib, os, sys

try:
    sys.stdout.reconfigure(encoding='utf-8')  # Windows: consola cp1252 revienta con ✓/…
except Exception:
    pass

def h(x): return int(x, 16) if isinstance(x, str) else int(x)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--patches', required=True)
    ap.add_argument('--streams', required=True, help='dir con stream_00.bin / stream_01.bin')
    ap.add_argument('--emit-fixed', default=None, help='dir donde escribir stream_XX_fixed.bin')
    a = ap.parse_args()

    spec = json.load(open(a.patches, encoding='utf-8'))
    bases = {k: h(v['base_va']) for k, v in spec['streams'].items()}
    raw = {}
    for name in spec['streams']:
        p = os.path.join(a.streams, f'{name}.bin')
        raw[name] = bytearray(open(p, 'rb').read())

    active, declared = [], []
    for f in spec['features']:
        (active if f['status'] == 'active' else declared).append(f)

    # Verificar + aplicar (en copia) las features activas
    patched = {name: bytearray(raw[name]) for name in raw}
    errors, applied = [], []
    for f in active:
        st = f['stream']
        for w in f['words']:
            off, old, new = h(w['file_off']), h(w['old']), h(w['new'])
            va_decl = h(w['va'])
            va_calc = bases[st] + off
            if va_calc != va_decl:
                errors.append(f"{f['id']} @{off:#x}: VA declarada {va_decl:#x} != base+off {va_calc:#x}")
                continue
            got = struct.unpack_from('<I', patched[st], off)[0]
            if got != old:
                errors.append(f"{f['id']} {st}@{off:#x}: leido {got:#010x} != old {old:#010x}")
                continue
            struct.pack_into('<I', patched[st], off, new)
            applied.append((f['id'], st, off, old, new))

    print("=== build_mod :: VERIFICACION ===")
    print(f"firmware {spec['firmware']}  mod {spec['mod']}")
    print(f"features activas: {len(active)}  declaradas (no montables aun): {len(declared)}\n")

    if errors:
        print("ABORTADO - no coinciden los bytes originales:")
        for e in errors: print("  ✗", e)
        sys.exit(1)

    print("words aplicadas (verificadas contra stream):")
    for fid, st, off, old, new in applied:
        print(f"  ✓ {fid:22s} {st} @{off:#08x}  {old:#010x} -> {new:#010x}")

    print("\nfeatures declaradas (pendientes):")
    for f in declared:
        print(f"  … {f['id']:22s} [{f['status']}] {f.get('blocker','')}")

    if a.emit_fixed:
        os.makedirs(a.emit_fixed, exist_ok=True)
        print("\nstreams parcheados (para boot-validar en emulador):")
        for name in patched:
            if patched[name] == raw[name]:
                continue
            op = os.path.join(a.emit_fixed, f'{name}_fixed.bin')
            open(op, 'wb').write(patched[name])
            sha = hashlib.sha256(patched[name]).hexdigest()
            print(f"  {op}  sha256={sha[:16]}…")

    print("\nOK — paquete coherente. Montaje real en SD: loader FJMODP01 + sd-boot-v2-xp5 (no en este entorno).")

if __name__ == '__main__':
    main()
